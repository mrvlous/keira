// SPDX-License-Identifier: GPL-2.0-only
//
// Copyright (C) 2026 Moh. Ananda Firmansyah Putra
//
// This program is free software; you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation; version 2 of the License.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.

//! Swap space backing store and page allocation manager.

pub mod manager {
    pub const MAX_SWAP_SLOTS: usize = 16384;

    pub const SWAP_BITMAP_WORDS: usize = MAX_SWAP_SLOTS / 64;

    /// `SWAPSPACE2` v1 signature located in the last 10 bytes of backend page `0`.
    pub const SWAP_MAGIC_V1: &[u8; 10] = b"SWAPSPACE2";

    static mut SWAP_ACTIVE: bool = false;
    static mut SWAP_DEVICE: [u8; 64] = [0u8; 64];
    static mut SWAP_DEVICE_LEN: usize = 0;
    static mut SWAP_BITMAP: [u64; SWAP_BITMAP_WORDS] = [0u64; SWAP_BITMAP_WORDS];
    static mut SWAP_TOTAL_PAGES: u64 = 0;
    static mut SWAP_USED_PAGES: u64 = 0;
    static mut SWAP_IN_COUNT: u64 = 0;
    static mut SWAP_OUT_COUNT: u64 = 0;
    static mut SWAP_BACKEND_READ: Option<SwapReadHook> = None;
    static mut SWAP_BACKEND_WRITE: Option<SwapWriteHook> = None;
    static mut SWAP_BACKEND_CAPACITY: u64 = MAX_SWAP_SLOTS as u64;

    pub type SwapReadHook = fn(slot: usize, buf: &mut [u8; 4096]) -> Result<(), &'static str>;
    pub type SwapWriteHook = fn(slot: usize, data: &[u8; 4096]) -> Result<(), &'static str>;

    /// Registers a persistent block backend for swap slot page reads and writes.
    ///
    /// # Safety
    ///
    /// Callers must invoke this during single-threaded kernel initialization before swap I/O.
    pub unsafe fn register_swap_backend(
        read_hook: SwapReadHook,
        write_hook: SwapWriteHook,
        capacity_slots: u64,
    ) {
        SWAP_BACKEND_READ = Some(read_hook);
        SWAP_BACKEND_WRITE = Some(write_hook);
        SWAP_BACKEND_CAPACITY = core::cmp::min(capacity_slots, MAX_SWAP_SLOTS as u64);
    }

    /// Returns true when a persistent swap backend has been registered.
    pub fn has_backend() -> bool {
        // SAFETY: Hook registration occurs during single-threaded initialization.
        unsafe { SWAP_BACKEND_READ.is_some() && SWAP_BACKEND_WRITE.is_some() }
    }

    /// Reads raw backend device page `page` (page 0 holds the swap signature header).
    fn read_raw_page(page: usize, buf: &mut [u8; 4096]) -> Result<(), &'static str> {
        // SAFETY: Swap backend hooks are registered once during kernel initialization.
        let hook = unsafe { SWAP_BACKEND_READ }.ok_or("Swap backend unavailable")?;
        hook(page, buf)
    }

    /// Writes one 4 KiB page to the backend storage for `slot`.
    ///
    /// Slot `0` maps to backend page `1` because page `0` carries the swap header.
    pub fn write_swap_page(slot: usize, data: &[u8; 4096]) -> Result<(), &'static str> {
        // SAFETY: Swap backend hooks are registered once during kernel initialization.
        let hook = unsafe { SWAP_BACKEND_WRITE }.ok_or("Swap backend unavailable")?;
        hook(slot + 1, data)
    }

    /// Reads one 4 KiB page from the backend storage for `slot`.
    ///
    /// Slot `0` maps to backend page `1` because page `0` carries the swap header.
    pub fn read_swap_page(slot: usize, buf: &mut [u8; 4096]) -> Result<(), &'static str> {
        read_raw_page(slot + 1, buf)
    }

    /// Parses the `SWAPSPACE2` v1 signature header stored in backend page `0`.
    ///
    /// Returns the header-declared last usable swap page index.
    fn validate_swap_header() -> Result<u64, &'static str> {
        let mut header = [0u8; 4096];
        read_raw_page(0, &mut header)?;
        if &header[4086..4096] != SWAP_MAGIC_V1 {
            return Err("Swap: missing SWAPSPACE2 signature header");
        }
        let last_page =
            u32::from_le_bytes([header[1028], header[1029], header[1030], header[1031]]) as u64;
        if last_page == 0 {
            return Err("Swap: header declares zero usable pages");
        }
        Ok(last_page)
    }

    /// Resets swap backend hooks to the default in-memory slot-only mode.
    pub fn clear_swap_backend() {
        // SAFETY: Callers serialize swap subsystem state transitions.
        unsafe {
            SWAP_BACKEND_READ = None;
            SWAP_BACKEND_WRITE = None;
            SWAP_BACKEND_CAPACITY = MAX_SWAP_SLOTS as u64;
        }
    }

    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct SwapStats {
        pub active: bool,
        pub device: [u8; 64],
        pub device_len: usize,
        pub total_pages: u64,
        pub used_pages: u64,
        pub free_pages: u64,
        pub swap_in_count: u64,
        pub swap_out_count: u64,
    }

    pub fn swapon(path: &str, _swapflags: i32) -> Result<(), &'static str> {
        // Validate the on-disk signature before publishing any swap slot capacity.
        let declared_pages = if has_backend() {
            Some(validate_swap_header()?)
        } else {
            None
        };

        // SAFETY: `copy_len <= 63` bounds `SWAP_DEVICE` and callers serialize swap state access.
        unsafe {
            if SWAP_ACTIVE {
                return Err("Swap space is already active");
            }

            let bytes = path.as_bytes();
            let copy_len = core::cmp::min(bytes.len(), 63);
            SWAP_DEVICE = [0u8; 64];
            SWAP_DEVICE[..copy_len].copy_from_slice(&bytes[..copy_len]);
            SWAP_DEVICE_LEN = copy_len;

            // Backend page 0 holds the signature, so usable slots are bounded by both the
            // header-declared page count and the remaining device capacity.
            let capacity_slots = SWAP_BACKEND_CAPACITY.saturating_sub(1);
            let usable = match declared_pages {
                Some(pages) => pages.min(capacity_slots),
                None => SWAP_BACKEND_CAPACITY,
            }
            .min(MAX_SWAP_SLOTS as u64);
            if usable == 0 {
                return Err("Swap: no usable swap slots on backend");
            }

            SWAP_BITMAP = [0u64; SWAP_BITMAP_WORDS];
            SWAP_TOTAL_PAGES = usable;
            SWAP_USED_PAGES = 0;
            SWAP_IN_COUNT = 0;
            SWAP_OUT_COUNT = 0;
            SWAP_ACTIVE = true;
        }
        Ok(())
    }

    /// Enables swap space at the null-terminated path pointer passed from a syscall.
    ///
    /// # Safety
    ///
    /// If `path_ptr` is non-null, it must point to a readable null-terminated byte string (or
    /// at least 64 readable bytes) that is not mutated during the call. Callers must serialize
    /// access to the global swap manager state (`SWAP_ACTIVE`, `SWAP_DEVICE` and `SWAP_BITMAP`).
    pub unsafe fn sys_swapon(path_ptr: *const u8, swapflags: i32) -> Result<u64, &'static str> {
        let path = if !path_ptr.is_null() {
            let mut len = 0;
            while len < 64 && *path_ptr.add(len) != 0 {
                len += 1;
            }
            core::str::from_utf8(core::slice::from_raw_parts(path_ptr, len)).unwrap_or("/swapfile")
        } else {
            "/swapfile"
        };

        swapon(path, swapflags).map(|_| 0)
    }

    pub fn swapoff(_path: Option<&str>) -> Result<(), &'static str> {
        // SAFETY: Callers serialize access to `SWAP_ACTIVE` and global swap state.
        unsafe {
            if !SWAP_ACTIVE {
                return Err("Swap space is not active");
            }
            if SWAP_USED_PAGES > 0 {
                return Err("Swap space is still in use");
            }

            SWAP_ACTIVE = false;
            SWAP_BITMAP = [0u64; SWAP_BITMAP_WORDS];
            SWAP_USED_PAGES = 0;
            SWAP_TOTAL_PAGES = 0;
        }
        Ok(())
    }

    /// Disables active swap space for the optional null-terminated path pointer.
    ///
    /// # Safety
    ///
    /// If `path_ptr` is non-null, it must point to a readable null-terminated byte string (or
    /// at least 64 readable bytes) that is not mutated during the call. Callers must serialize
    /// access to the global swap manager state (`SWAP_ACTIVE`, `SWAP_BITMAP` and counters).
    pub unsafe fn sys_swapoff(path_ptr: *const u8) -> Result<u64, &'static str> {
        let path = if !path_ptr.is_null() {
            let mut len = 0;
            while len < 64 && *path_ptr.add(len) != 0 {
                len += 1;
            }
            core::str::from_utf8(core::slice::from_raw_parts(path_ptr, len)).ok()
        } else {
            None
        };

        swapoff(path).map(|_| 0)
    }

    pub fn is_active() -> bool {
        // SAFETY: Reads `SWAP_ACTIVE` while swap configuration updates are serialized.
        unsafe { SWAP_ACTIVE }
    }

    pub fn alloc_swap_slot() -> Option<usize> {
        // SAFETY: `word != u64::MAX` keeps `bit_idx < 64` and callers serialize swap state.
        unsafe {
            if !SWAP_ACTIVE || SWAP_USED_PAGES >= SWAP_TOTAL_PAGES {
                return None;
            }

            for (word_idx, word_ref) in SWAP_BITMAP.iter_mut().enumerate() {
                let word = *word_ref;
                if word != u64::MAX {
                    let bit_idx = (!word).trailing_zeros() as usize;
                    *word_ref |= 1u64 << bit_idx;
                    SWAP_USED_PAGES += 1;
                    SWAP_OUT_COUNT += 1;
                    return Some(word_idx * 64 + bit_idx);
                }
            }
        }
        None
    }

    pub fn free_swap_slot(slot: usize) -> Result<(), &'static str> {
        // SAFETY: `slot < MAX_SWAP_SLOTS` bounds `SWAP_BITMAP` and callers serialize swap state.
        unsafe {
            if !SWAP_ACTIVE {
                return Err("Swap is not active");
            }
            if slot >= MAX_SWAP_SLOTS {
                return Err("Invalid swap slot index");
            }

            let word_idx = slot / 64;
            let bit_idx = slot % 64;
            let mask = 1u64 << bit_idx;

            if (SWAP_BITMAP[word_idx] & mask) == 0 {
                return Err("Swap slot was not allocated");
            }

            SWAP_BITMAP[word_idx] &= !mask;
            SWAP_USED_PAGES = SWAP_USED_PAGES.saturating_sub(1);
            SWAP_IN_COUNT += 1;
            Ok(())
        }
    }

    pub fn swap_stats() -> SwapStats {
        // SAFETY: Reads global swap counters while swap mutations are serialized.
        unsafe {
            let free = SWAP_TOTAL_PAGES.saturating_sub(SWAP_USED_PAGES);
            SwapStats {
                active: SWAP_ACTIVE,
                device: SWAP_DEVICE,
                device_len: SWAP_DEVICE_LEN,
                total_pages: SWAP_TOTAL_PAGES,
                used_pages: SWAP_USED_PAGES,
                free_pages: free,
                swap_in_count: SWAP_IN_COUNT,
                swap_out_count: SWAP_OUT_COUNT,
            }
        }
    }
}

pub use self::manager::*;
