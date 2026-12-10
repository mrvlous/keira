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

//! Tar archive reader operations, file listings and bounds verification.

pub mod bounds {
    pub static mut INITRD_START: u64 = 0;

    pub static mut INITRD_END: u64 = 0;

    pub fn init(start: u64, end: u64) {
        // SAFETY: Called once during single-threaded boot before initrd readers run.
        unsafe {
            INITRD_START = start;
            INITRD_END = end;
        }
    }

    /// Validates and decodes the USTAR header at `addr` within `[INITRD_START, end)`.
    ///
    /// # Safety
    ///
    /// `addr` must point to a valid, readable 512-byte USTAR header within `[INITRD_START, end)`
    /// mapped in the active address space for the `'static` slice lifetime returned.
    pub(crate) unsafe fn read_tar_entry(
        addr: u64,
        end: u64,
    ) -> Option<(u64, &'static str, u8, u64)> {
        if end.saturating_sub(addr) < 512 {
            return None;
        }
        let name_ptr = addr as *const u8;
        if *name_ptr == 0 {
            return None;
        }
        let size_slice = core::slice::from_raw_parts((addr + 124) as *const u8, 11);
        let size = crate::tar::header::octal_str_to_u64(size_slice);
        let aligned_data = size.div_ceil(512).checked_mul(512)?;
        let next_addr = addr.checked_add(512)?.checked_add(aligned_data)?;
        if next_addr > end {
            return None;
        }
        let mut name_len = 0;
        while name_len < 100 && *(name_ptr.add(name_len)) != 0 {
            name_len += 1;
        }
        let name = core::str::from_utf8(core::slice::from_raw_parts(name_ptr, name_len))
            .unwrap_or("unknown");
        let typeflag = *((addr + 156) as *const u8);
        Some((size, name, typeflag, next_addr))
    }

    /// Returns whether a non-empty USTAR initrd payload has been registered by the bootloader.
    pub fn is_initrd_loaded() -> bool {
        // SAFETY: `INITRD_START` and `INITRD_END` are set once at boot and read-only afterward.
        unsafe { INITRD_START != 0 && INITRD_END > INITRD_START }
    }
}

pub mod listing {
    use super::bounds::{read_tar_entry, INITRD_END, INITRD_START};
    use crate::tar::header::{TYPEFLAG_DIRECTORY, TYPEFLAG_REGULAR, TYPEFLAG_REGULAR_ALT};
    use keira_io::vga;

    pub fn list_files() {
        // SAFETY: `INITRD_START` is set once at boot and never mutated concurrently.
        let mut addr = unsafe { INITRD_START };
        // SAFETY: `INITRD_END` is set once at boot and never mutated concurrently.
        let end = unsafe { INITRD_END };
        if addr == 0 || end == 0 {
            vga::set_color(vga::Color::LightRed, vga::Color::Black);
            vga::print_str("Initrd not loaded.\n");
            vga::set_color(vga::Color::LightGrey, vga::Color::Black);
            return;
        }

        vga::set_color(vga::Color::White, vga::Color::Black);
        vga::print_str("Files in Initrd:\n");
        // SAFETY: `addr` stays within `[INITRD_START, end)` and points to a mapped USTAR header.
        while let Some((size, name, typeflag, next_addr)) = unsafe { read_tar_entry(addr, end) } {
            if typeflag == TYPEFLAG_REGULAR || typeflag == TYPEFLAG_REGULAR_ALT {
                vga::set_color(vga::Color::LightGrey, vga::Color::Black);
                vga::print_str("  [file] ");
                vga::print_str(name);
                vga::print_str(" (");
                vga::print_u64(size);
                vga::print_str(" bytes)\n");
            } else if typeflag == TYPEFLAG_DIRECTORY {
                vga::set_color(vga::Color::White, vga::Color::Black);
                vga::print_str("  [dir]  ");
                vga::print_str(name);
                vga::print_str("\n");
            }

            addr = next_addr;
        }
        vga::set_color(vga::Color::LightGrey, vga::Color::Black);
    }

    pub fn cat_file(path: &str) {
        // SAFETY: `INITRD_START` is set once at boot and never mutated concurrently.
        let mut addr = unsafe { INITRD_START };
        // SAFETY: `INITRD_END` is set once at boot and never mutated concurrently.
        let end = unsafe { INITRD_END };
        if addr == 0 || end == 0 {
            vga::set_color(vga::Color::LightRed, vga::Color::Black);
            vga::print_str("Initrd not loaded.\n");
            vga::set_color(vga::Color::LightGrey, vga::Color::Black);
            return;
        }

        let search_name = path.strip_prefix('/').unwrap_or(path);

        // SAFETY: `addr` stays within `[INITRD_START, end)` and points to a mapped USTAR header.
        while let Some((size, name, _, next_addr)) = unsafe { read_tar_entry(addr, end) } {
            if name == search_name || name.strip_prefix("./") == Some(search_name) {
                let data_ptr = (addr + 512) as *const u8;
                // SAFETY: `read_tar_entry` verified `size` bytes at `data_ptr` lie before `end`.
                let slice = unsafe { core::slice::from_raw_parts(data_ptr, size as usize) };
                if let Ok(s) = core::str::from_utf8(slice) {
                    vga::set_color(vga::Color::White, vga::Color::Black);
                    vga::print_str(s);
                    vga::print_str("\n");
                    vga::set_color(vga::Color::LightGrey, vga::Color::Black);
                } else {
                    vga::set_color(vga::Color::Yellow, vga::Color::Black);
                    vga::print_str("Binary file (cannot display as UTF-8 string)\n");
                    vga::set_color(vga::Color::LightGrey, vga::Color::Black);
                }
                return;
            }

            addr = next_addr;
        }

        vga::set_color(vga::Color::LightRed, vga::Color::Black);
        vga::print_str("File not found in Initrd: ");
        vga::print_str(path);
        vga::print_str("\n");
        vga::set_color(vga::Color::LightGrey, vga::Color::Black);
    }
}

pub mod ops {
    use super::bounds::{read_tar_entry, INITRD_END, INITRD_START};

    pub fn exists(path: &str) -> bool {
        // SAFETY: `INITRD_START` is set once at boot and never mutated concurrently.
        let mut addr = unsafe { INITRD_START };
        // SAFETY: `INITRD_END` is set once at boot and never mutated concurrently.
        let end = unsafe { INITRD_END };
        if addr == 0 || end == 0 {
            return false;
        }

        let search_name = path.strip_prefix('/').unwrap_or(path);

        // SAFETY: `addr` stays within `[INITRD_START, end)` and points to a mapped USTAR header.
        while let Some((_, name, _, next_addr)) = unsafe { read_tar_entry(addr, end) } {
            if name == search_name || name.strip_prefix("./") == Some(search_name) {
                return true;
            }
            addr = next_addr;
        }

        false
    }

    pub fn get_file_size(path: &str) -> Result<usize, &'static str> {
        // SAFETY: `INITRD_START` is set once at boot and never mutated concurrently.
        let mut addr = unsafe { INITRD_START };
        // SAFETY: `INITRD_END` is set once at boot and never mutated concurrently.
        let end = unsafe { INITRD_END };
        if addr == 0 || end == 0 {
            return Err("Initrd not loaded");
        }

        let search_name = path.strip_prefix('/').unwrap_or(path);

        // SAFETY: `addr` stays within `[INITRD_START, end)` and points to a mapped USTAR header.
        while let Some((size, name, _, next_addr)) = unsafe { read_tar_entry(addr, end) } {
            if name == search_name || name.strip_prefix("./") == Some(search_name) {
                return Ok(size as usize);
            }
            addr = next_addr;
        }

        Err("File not found in Initrd")
    }

    pub fn read_file_content(path: &str, buf: &mut [u8]) -> Result<usize, &'static str> {
        // SAFETY: `INITRD_START` is set once at boot and never mutated concurrently.
        let mut addr = unsafe { INITRD_START };
        // SAFETY: `INITRD_END` is set once at boot and never mutated concurrently.
        let end = unsafe { INITRD_END };
        if addr == 0 || end == 0 {
            return Err("Initrd not loaded");
        }

        let search_name = path.strip_prefix('/').unwrap_or(path);

        // SAFETY: `addr` stays within `[INITRD_START, end)` and points to a mapped USTAR header.
        while let Some((size, name, _, next_addr)) = unsafe { read_tar_entry(addr, end) } {
            if name == search_name || name.strip_prefix("./") == Some(search_name) {
                let data_ptr = (addr + 512) as *const u8;
                let read_len = core::cmp::min(size as usize, buf.len());
                // SAFETY: `read_len` fits in `[data_ptr, end)` and disjoint writable `buf`.
                unsafe {
                    core::ptr::copy_nonoverlapping(data_ptr, buf.as_mut_ptr(), read_len);
                }
                return Ok(read_len);
            }
            addr = next_addr;
        }

        Err("File not found in Initrd")
    }

    pub fn read_file_offset(
        path: &str,
        offset: u64,
        buf: &mut [u8],
    ) -> Result<usize, &'static str> {
        // SAFETY: `INITRD_START` is set once at boot and never mutated concurrently.
        let mut addr = unsafe { INITRD_START };
        // SAFETY: `INITRD_END` is set once at boot and never mutated concurrently.
        let end = unsafe { INITRD_END };
        if addr == 0 || end == 0 {
            return Err("Initrd not loaded");
        }

        let search_name = path.strip_prefix('/').unwrap_or(path);

        // SAFETY: `addr` stays within `[INITRD_START, end)` and points to a mapped USTAR header.
        while let Some((size, name, _, next_addr)) = unsafe { read_tar_entry(addr, end) } {
            if name == search_name || name.strip_prefix("./") == Some(search_name) {
                if offset >= size {
                    return Ok(0);
                }
                let data_ptr = (addr + 512 + offset) as *const u8;
                let avail = (size - offset) as usize;
                let read_len = core::cmp::min(avail, buf.len());
                // SAFETY: `offset < size` and `read_len <= avail.min(buf.len())` fit within
                // mapped initrd and disjoint writable `buf`.
                unsafe {
                    core::ptr::copy_nonoverlapping(data_ptr, buf.as_mut_ptr(), read_len);
                }
                return Ok(read_len);
            }
            addr = next_addr;
        }

        Err("File not found in Initrd")
    }
}

pub use self::bounds::*;
pub use self::listing::*;
pub use self::ops::*;
