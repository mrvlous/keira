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

    static mut SWAP_ACTIVE: bool = false;
    static mut SWAP_DEVICE: [u8; 64] = [0u8; 64];
    static mut SWAP_DEVICE_LEN: usize = 0;
    static mut SWAP_BITMAP: [u64; SWAP_BITMAP_WORDS] = [0u64; SWAP_BITMAP_WORDS];
    static mut SWAP_TOTAL_PAGES: u64 = 0;
    static mut SWAP_USED_PAGES: u64 = 0;
    static mut SWAP_IN_COUNT: u64 = 0;
    static mut SWAP_OUT_COUNT: u64 = 0;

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

            SWAP_BITMAP = [0u64; SWAP_BITMAP_WORDS];
            SWAP_TOTAL_PAGES = MAX_SWAP_SLOTS as u64;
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
