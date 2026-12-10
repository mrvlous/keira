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

//! Physical memory manager telemetry metrics and runtime invariant checks.

pub mod invariants {
    #[cfg(not(test))]
    use super::super::frame::bitmap::FREE_LIST_HEAD;
    use super::super::frame::bitmap::{ALLOCATION_BITMAP, TOTAL_USABLE_RAM, USED_FRAMES_COUNT};
    #[cfg(not(test))]
    use super::super::frame::types::MAX_TRACKED_FRAMES;
    use super::super::frame::types::PAGE_SIZE;
    #[cfg(not(test))]
    use super::super::region::descriptor::is_valid_ram_range;
    use super::super::sync::PmmGuard;

    pub fn verify_pmm_invariants_locked() -> Result<(), &'static str> {
        // SAFETY: Callers hold `PmmGuard` and each free-list node is checked as valid RAM.
        unsafe {
            let mut bitmap_allocated_count: u64 = 0;
            for word in ALLOCATION_BITMAP.iter() {
                bitmap_allocated_count += word.count_ones() as u64;
            }

            if bitmap_allocated_count != USED_FRAMES_COUNT {
                return Err("Invariant violation: bitmap allocated count != USED_FRAMES_COUNT");
            }

            let total = TOTAL_USABLE_RAM;
            let used = USED_FRAMES_COUNT * PAGE_SIZE;
            if used > total {
                return Err("Invariant violation: used memory exceeds total memory");
            }

            #[cfg(not(test))]
            {
                let mut curr = FREE_LIST_HEAD;
                let mut visited = 0;
                while curr != 0 {
                    if !is_valid_ram_range(curr, PAGE_SIZE) {
                        return Err(
                            "Invariant violation: free-list node is not in a valid usable RAM region",
                        );
                    }
                    let frame_idx = (curr / PAGE_SIZE) as usize;
                    if frame_idx < MAX_TRACKED_FRAMES {
                        let word_idx = frame_idx / 64;
                        let bit_idx = frame_idx % 64;
                        if (ALLOCATION_BITMAP[word_idx] & (1u64 << bit_idx)) != 0 {
                            return Err(
                                "Invariant violation: free-list frame is marked allocated in bitmap",
                            );
                        }
                    }
                    curr = *(curr as *const u64);
                    visited += 1;
                    if visited > MAX_TRACKED_FRAMES {
                        return Err("Invariant violation: cyclic free-list detected");
                    }
                }
            }

            Ok(())
        }
    }

    pub fn verify_pmm_invariants() -> Result<(), &'static str> {
        let _guard = PmmGuard::lock();
        verify_pmm_invariants_locked()
    }
}

pub mod metrics {
    use super::super::frame::bitmap::{TOTAL_USABLE_RAM, USED_FRAMES_COUNT};
    use super::super::frame::types::PAGE_SIZE;
    use super::super::region::descriptor::MAX_PHYS_ADDR;
    use super::super::sync::PmmGuard;

    pub fn total_memory() -> u64 {
        let _guard = PmmGuard::lock();
        // SAFETY: `PmmGuard` serializes access to `TOTAL_USABLE_RAM`.
        unsafe { TOTAL_USABLE_RAM }
    }

    pub fn total_usable_memory() -> u64 {
        total_memory()
    }

    pub fn max_physical_address() -> u64 {
        let _guard = PmmGuard::lock();
        // SAFETY: `PmmGuard` serializes access to `MAX_PHYS_ADDR`.
        unsafe { MAX_PHYS_ADDR }
    }

    pub fn used_memory() -> u64 {
        let _guard = PmmGuard::lock();
        // SAFETY: `PmmGuard` serializes access to `USED_FRAMES_COUNT`.
        unsafe { USED_FRAMES_COUNT * PAGE_SIZE }
    }

    pub fn free_memory() -> u64 {
        let _guard = PmmGuard::lock();
        // SAFETY: `PmmGuard` serializes access to `TOTAL_USABLE_RAM`.
        let total = unsafe { TOTAL_USABLE_RAM };
        // SAFETY: `PmmGuard` serializes access to `USED_FRAMES_COUNT`.
        let used = unsafe { USED_FRAMES_COUNT * PAGE_SIZE };
        total.saturating_sub(used)
    }

    pub fn get_stats() -> (u64, u64, u64) {
        (total_memory(), used_memory(), free_memory())
    }
}

pub use self::invariants::*;
pub use self::metrics::*;
