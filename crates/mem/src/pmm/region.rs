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

//! Physical memory region descriptors and early boot memory map parsing.

pub mod descriptor {
    use super::super::frame::types::{
        KERNEL_BASE_1MB, MAX_PHYS_ADDR_LIMIT, MAX_REGIONS, PAGE_SIZE,
    };

    #[derive(Clone, Copy, Debug)]
    pub struct UsableRegion {
        pub start: u64,
        pub end: u64,
        pub current: u64,
    }

    pub(crate) static mut REGIONS: [UsableRegion; MAX_REGIONS] = [UsableRegion {
        start: 0,
        end: 0,
        current: 0,
    }; MAX_REGIONS];

    pub(crate) static mut REGION_COUNT: usize = 0;
    pub(crate) static mut CURRENT_REGION_IDX: usize = 0;
    pub(crate) static mut MAX_PHYS_ADDR: u64 = 0;

    pub fn is_valid_ram_range(start: u64, size: u64) -> bool {
        if size == 0 || !start.is_multiple_of(PAGE_SIZE) {
            return false;
        }
        let end = match start.checked_add(size) {
            Some(e) => e,
            None => return false,
        };
        if start < KERNEL_BASE_1MB || end > MAX_PHYS_ADDR_LIMIT {
            return false;
        }
        // SAFETY: `REGIONS` and `MAX_PHYS_ADDR` are set at boot or modified under `PmmGuard`.
        unsafe {
            if REGION_COUNT > 0 {
                for region in REGIONS.iter().take(REGION_COUNT) {
                    if start >= region.start && end <= region.end {
                        return true;
                    }
                }
                return false;
            }
            if MAX_PHYS_ADDR > 0 && end <= MAX_PHYS_ADDR {
                return true;
            }
        }
        false
    }
}

pub mod boot {
    use super::super::frame::bitmap::{mark_frame_allocated, TOTAL_USABLE_RAM};
    use super::super::frame::types::{MAX_PHYS_ADDR_LIMIT, MAX_REGIONS, PAGE_SIZE};
    use super::super::sync::PmmGuard;
    use super::descriptor::{UsableRegion, MAX_PHYS_ADDR, REGIONS, REGION_COUNT};

    /// Initializes physical memory regions and buddy zones from Multiboot2 descriptors.
    ///
    /// # Safety
    ///
    /// `multiboot_info_ptr` must point to a readable, properly terminated Multiboot2 info
    /// structure whose memory map tag bounds (`tag_size` and `entry_size`) are valid.
    /// `kernel_end` must accurately mark the end of the kernel image and early boot data. Identity
    /// mapping must cover seeded memory up to `BUDDY_IDENTITY_CAP`.
    pub unsafe fn init(multiboot_info_ptr: u64, kernel_end: u64) {
        let _guard = PmmGuard::lock();
        let mut mmap_tag_ptr: u64 = 0;

        let aligned_kernel_end = (kernel_end + PAGE_SIZE - 1) & !(PAGE_SIZE - 1);
        let mut kaddr = 0u64;
        while kaddr < aligned_kernel_end {
            mark_frame_allocated(kaddr);
            kaddr += PAGE_SIZE;
        }

        let mut addr = multiboot_info_ptr + 8;
        loop {
            let tag_type = *(addr as *const u32);
            let tag_size = *((addr + 4) as *const u32);
            if tag_type == 0 {
                break;
            }
            if tag_type == 6 {
                mmap_tag_ptr = addr;
                break;
            }
            addr += ((tag_size as u64) + 7) & !7;
        }

        if mmap_tag_ptr == 0 {
            let start = aligned_kernel_end;
            let size = 32 * 1024 * 1024;
            let capped_end = (start + size).min(MAX_PHYS_ADDR_LIMIT);
            REGIONS[0] = UsableRegion {
                start,
                end: capped_end,
                current: start,
            };
            REGION_COUNT = 1;
            TOTAL_USABLE_RAM = capped_end.saturating_sub(start);
            MAX_PHYS_ADDR = capped_end;
            super::super::zone::init_zones(&REGIONS[..REGION_COUNT]);
            super::super::zone::seed_usable_regions(&mut REGIONS[..REGION_COUNT]);
            return;
        }

        let entry_size = *((mmap_tag_ptr + 8) as *const u32) as u64;
        let tag_size = *((mmap_tag_ptr + 4) as *const u32) as u64;

        let entries_start = mmap_tag_ptr + 16;
        let entries_end = mmap_tag_ptr + tag_size;

        let mut entry_ptr = entries_start;
        while entry_ptr < entries_end {
            let base_addr = *(entry_ptr as *const u64);
            let length = *((entry_ptr + 8) as *const u64);
            let entry_type = *((entry_ptr + 16) as *const u32);

            let seg_end = base_addr.saturating_add(length);
            if seg_end > MAX_PHYS_ADDR {
                MAX_PHYS_ADDR = seg_end.min(MAX_PHYS_ADDR_LIMIT);
            }

            if entry_type == 1 && length >= PAGE_SIZE && base_addr < MAX_PHYS_ADDR_LIMIT {
                let capped_seg_end = seg_end.min(MAX_PHYS_ADDR_LIMIT);

                let safe_start = if base_addr < aligned_kernel_end {
                    aligned_kernel_end
                } else if base_addr < 0x100000 {
                    0x100000
                } else {
                    (base_addr + PAGE_SIZE - 1) & !(PAGE_SIZE - 1)
                };

                if capped_seg_end > safe_start && (capped_seg_end - safe_start) >= PAGE_SIZE {
                    let aligned_end = capped_seg_end & !(PAGE_SIZE - 1);
                    TOTAL_USABLE_RAM += aligned_end - safe_start;
                    if REGION_COUNT < MAX_REGIONS {
                        REGIONS[REGION_COUNT] = UsableRegion {
                            start: safe_start,
                            end: aligned_end,
                            current: safe_start,
                        };
                        REGION_COUNT += 1;
                    }
                }
            }

            entry_ptr += entry_size;
        }

        super::super::zone::init_zones(&REGIONS[..REGION_COUNT]);
        super::super::zone::seed_usable_regions(&mut REGIONS[..REGION_COUNT]);
    }
}

pub use self::boot::*;
pub use self::descriptor::*;
