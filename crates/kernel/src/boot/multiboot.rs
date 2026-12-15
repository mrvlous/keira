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

//! Multiboot2 tag definitions, magic constants and boot payload descriptors.

pub const MULTIBOOT2_BOOTLOADER_MAGIC: u32 = 0x36d76289;

pub const TAG_TYPE_END: u32 = 0;
pub const TAG_TYPE_CMDLINE: u32 = 1;
pub const TAG_TYPE_BOOT_LOADER_NAME: u32 = 2;
pub const TAG_TYPE_MODULE: u32 = 3;
pub const TAG_TYPE_BASIC_MEMINFO: u32 = 4;
pub const TAG_TYPE_BOOTDEV: u32 = 5;
pub const TAG_TYPE_MMAP: u32 = 6;
pub const TAG_TYPE_VBE: u32 = 7;
pub const TAG_TYPE_FRAMEBUFFER: u32 = 8;
pub const TAG_TYPE_ELF_SECTIONS: u32 = 9;
pub const TAG_TYPE_APM: u32 = 10;
pub const TAG_TYPE_EFI32: u32 = 11;
pub const TAG_TYPE_EFI64: u32 = 12;
pub const TAG_TYPE_SMBIOS: u32 = 13;
pub const TAG_TYPE_ACPI_OLD: u32 = 14;
pub const TAG_TYPE_ACPI_NEW: u32 = 15;
pub const TAG_TYPE_NETWORK: u32 = 16;
pub const TAG_TYPE_LOAD_BASE_ADDR: u32 = 21;

/// Parsed kernel boot payload information extracted from Multiboot2 tags.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct BootPayloadInfo {
    pub initrd_start: u64,
    pub initrd_end: u64,
    pub acpi_rsdp_ptr: u64,
    pub mem_lower_kb: u32,
    pub mem_upper_kb: u32,
    pub framebuffer_addr: u64,
    pub framebuffer_pitch: u32,
    pub framebuffer_width: u32,
    pub framebuffer_height: u32,
    pub framebuffer_bpp: u8,
}

use keira_fs::tar;
use keira_io::vga;

/// Parses the Multiboot2 boot information structure and records boot payload metadata.
///
/// # Safety
/// If `multiboot_info_ptr` is non-zero, it must point to a valid mapped Multiboot2 structure
/// terminated by `TAG_TYPE_END` whose tag headers and payloads are readable for their
/// declared `tag_size`. Callers must synchronize writes to `keira_io::vga::FRAMEBUFFER_*`.
pub unsafe fn parse_multiboot2(multiboot_info_ptr: usize) -> BootPayloadInfo {
    let mut payload = BootPayloadInfo::default();

    if multiboot_info_ptr == 0 {
        return payload;
    }

    let total_size = *(multiboot_info_ptr as *const u32) as usize;
    if total_size < 8 {
        return payload;
    }
    let mbi_end = multiboot_info_ptr.saturating_add(total_size);

    let mut addr = multiboot_info_ptr + 8;
    while addr.saturating_add(8) <= mbi_end {
        let tag_type = *(addr as *const u32);
        let tag_size = *((addr + 4) as *const u32);

        if tag_type == TAG_TYPE_END || tag_size < 8 {
            break;
        }
        if addr.saturating_add(tag_size as usize) > mbi_end {
            break;
        }

        match tag_type {
            TAG_TYPE_CMDLINE if tag_size > 8 => {
                let max_bytes = (tag_size as usize - 8).min(keira_core::MAX_CMDLINE_LEN);
                let raw_slice = core::slice::from_raw_parts((addr + 8) as *const u8, max_bytes);
                let nul_pos = raw_slice
                    .iter()
                    .position(|&b| b == 0)
                    .unwrap_or(raw_slice.len());
                if let Ok(cmdline_str) = core::str::from_utf8(&raw_slice[..nul_pos]) {
                    keira_core::set_boot_cmdline(cmdline_str);
                }
            }
            TAG_TYPE_MODULE if tag_size >= 16 => {
                let start = *((addr + 8) as *const u32) as u64;
                let end = *((addr + 12) as *const u32) as u64;
                payload.initrd_start = start;
                payload.initrd_end = end;
                tar::init(start, end);
            }
            TAG_TYPE_BASIC_MEMINFO if tag_size >= 16 => {
                payload.mem_lower_kb = *((addr + 8) as *const u32);
                payload.mem_upper_kb = *((addr + 12) as *const u32);
            }
            TAG_TYPE_FRAMEBUFFER if tag_size >= 30 => {
                let fb_addr = *((addr + 8) as *const u64);
                let fb_pitch = *((addr + 16) as *const u32);
                let fb_width = *((addr + 20) as *const u32);
                let fb_height = *((addr + 24) as *const u32);
                let fb_bpp = *((addr + 28) as *const u8);
                let fb_type = *((addr + 29) as *const u8);

                if fb_type == 1
                    && vga::is_valid_framebuffer_geometry(
                        fb_addr, fb_pitch, fb_width, fb_height, fb_bpp,
                    )
                {
                    payload.framebuffer_addr = fb_addr;
                    payload.framebuffer_pitch = fb_pitch;
                    payload.framebuffer_width = fb_width;
                    payload.framebuffer_height = fb_height;
                    payload.framebuffer_bpp = fb_bpp;

                    vga::FRAMEBUFFER_ADDR = fb_addr;
                    vga::FRAMEBUFFER_PITCH = fb_pitch;
                    vga::FRAMEBUFFER_WIDTH = fb_width;
                    vga::FRAMEBUFFER_HEIGHT = fb_height;
                    vga::FRAMEBUFFER_BPP = fb_bpp;
                }
            }
            TAG_TYPE_ACPI_OLD | TAG_TYPE_ACPI_NEW if tag_size > 8 => {
                payload.acpi_rsdp_ptr = (addr + 8) as u64;
            }
            _ => {}
        }

        addr += ((tag_size + 7) & !7) as usize;
    }

    if !keira_core::is_boot_cmdline_set() {
        #[cfg(kconfig_userland)]
        keira_core::set_boot_cmdline("console=tty0 quiet");
        #[cfg(not(kconfig_userland))]
        keira_core::set_boot_cmdline("console=ring0 quiet");
    }

    payload
}

pub mod types {
    pub use super::*;
}

pub mod parser {
    pub use super::parse_multiboot2;
}
