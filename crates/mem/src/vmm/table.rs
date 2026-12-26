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

//! x86_64 Page Table walk routines and page table entry (PTE) manipulation.

pub mod entry {
    pub const PAGE_PRESENT: u64 = 1 << 0;

    pub const PAGE_WRITABLE: u64 = 1 << 1;

    pub const PAGE_USER: u64 = 1 << 2;

    pub const PAGE_WRITE_THROUGH: u64 = 1 << 3;

    pub const PAGE_NO_CACHE: u64 = 1 << 4;

    pub const PAGE_ACCESSED: u64 = 1 << 5;

    pub const PAGE_DIRTY: u64 = 1 << 6;

    pub const PAGE_HUGE: u64 = 1 << 7;

    pub const PAGE_COW: u64 = 1 << 9;

    /// Software bit marking a non-present PTE that encodes a swap slot.
    pub const PAGE_SWAP: u64 = 1 << 10;

    /// Shift used to pack the swap slot index into the physical address field.
    pub const SWAP_PTE_SHIFT: u64 = 12;

    /// Mask storing swap slot bits in a software swap PTE.
    pub const SWAP_PTE_SLOT_MASK: u64 = 0x000F_FFFF_FFFF_F000 >> SWAP_PTE_SHIFT;

    /// Builds a non-present PTE encoding swap `slot` while preserving permission flags.
    pub const fn make_swap_pte(slot: u64, original_pte: u64) -> u64 {
        ((slot & SWAP_PTE_SLOT_MASK) << SWAP_PTE_SHIFT)
            | (original_pte
                & (PAGE_USER
                    | PAGE_WRITABLE
                    | PAGE_NO_EXECUTE
                    | PAGE_WRITE_THROUGH
                    | PAGE_NO_CACHE
                    | PAGE_ACCESSED
                    | PAGE_DIRTY))
            | PAGE_SWAP
    }

    /// Returns `true` when `pte` is a non-present swap marker.
    pub const fn is_swap_pte(pte: u64) -> bool {
        (pte & PAGE_PRESENT) == 0 && (pte & PAGE_SWAP) != 0
    }

    /// Extracts the swap slot index from a swap PTE.
    pub const fn swap_pte_slot(pte: u64) -> usize {
        ((pte & (SWAP_PTE_SLOT_MASK << SWAP_PTE_SHIFT)) >> SWAP_PTE_SHIFT) as usize
    }

    pub const PAGE_NO_EXECUTE: u64 = 1 << 63;

    pub const GB_1_IDENTITY_MAP: u64 = 0x4000_0000;

    pub const USER_MIN_VADDR: u64 = 0x0000_0000_0001_0000;

    pub const USER_MAX_VADDR: u64 = 0x0000_7FFF_FFFF_FFFF;

    pub const PTE_ADDR_MASK_4K: u64 = 0x000F_FFFF_FFFF_F000;

    pub const PTE_ADDR_MASK_2M: u64 = 0x000F_FFFF_FFE0_0000;

    pub const PTE_ADDR_MASK_1G: u64 = 0x000F_FFFF_C000_0000;

    pub const PTE_ADDR_MASK: u64 = PTE_ADDR_MASK_4K;

    pub fn translate_pte_to_phys(pte: u64, virtual_addr: u64, level: u8) -> u64 {
        match level {
            3 => (pte & PTE_ADDR_MASK_1G) | (virtual_addr & 0x3FFF_FFFF),
            2 => (pte & PTE_ADDR_MASK_2M) | (virtual_addr & 0x1F_FFFF),
            _ => (pte & PTE_ADDR_MASK_4K) | (virtual_addr & 0xFFF),
        }
    }

    pub static mut KASLR_SLIDE_OFFSET: u64 = 0x200000;

    pub fn get_kaslr_offset() -> u64 {
        // SAFETY: `KASLR_SLIDE_OFFSET` is read-only after early boot initialization.
        unsafe { KASLR_SLIDE_OFFSET }
    }
}

pub mod walk {
    use super::entry::PTE_ADDR_MASK;
    #[cfg(not(test))]
    use super::entry::{translate_pte_to_phys, PAGE_HUGE, PAGE_PRESENT};
    #[cfg(not(test))]
    use crate::pmm;
    use keira_arch::cpu::{read_cr3, write_cr3};

    static BOOT_PML4_PHYS: core::sync::atomic::AtomicUsize =
        core::sync::atomic::AtomicUsize::new(0);

    pub fn init_boot_pml4() {
        // SAFETY: Executed in Ring 0 during early VMM initialization to capture boot CR3.
        unsafe {
            let pml4 = active_pml4();
            if pml4 != 0 {
                BOOT_PML4_PHYS.store(pml4 as usize, core::sync::atomic::Ordering::SeqCst);
            }
        }
    }

    pub fn boot_pml4() -> u64 {
        let p = BOOT_PML4_PHYS.load(core::sync::atomic::Ordering::SeqCst);
        if p != 0 {
            p as u64
        } else {
            // SAFETY: Executed in Ring 0 when `BOOT_PML4_PHYS` has not yet been initialized.
            unsafe { active_pml4() }
        }
    }

    /// Returns the physical base address of the currently active PML4 from `CR3`.
    ///
    /// # Safety
    ///
    /// On bare-metal targets (`target_os = "none"`), must be executed in Ring 0 with privilege
    /// to read `CR3`.
    pub unsafe fn active_pml4() -> u64 {
        (read_cr3() as u64) & PTE_ADDR_MASK
    }

    /// Loads a new PML4 physical base address into `CR3` to switch address spaces.
    ///
    /// # Safety
    ///
    /// On bare-metal targets (`target_os = "none"`), must be executed in Ring 0 and `pml4_phys`
    /// must be a 4 KiB-aligned physical address of a valid PML4 mapping the active kernel code,
    /// stack and data.
    pub unsafe fn switch_address_space(pml4_phys: u64) {
        write_cr3(pml4_phys as usize);
    }

    /// Walks `pml4_phys` and returns `(entry, level)` (`3` = 1 GiB, `2` = 2 MiB, `1` = 4 KiB).
    ///
    /// # Safety
    ///
    /// Under `#[cfg(not(test))]`, `pml4_phys` and every valid RAM page-table frame traversed
    /// during the walk must be identity-mapped and readable for 4096 bytes without concurrent
    /// modification or reclamation.
    pub unsafe fn get_pte_with_level_in_pml4(
        pml4_phys: u64,
        virtual_addr: u64,
    ) -> Option<(u64, u8)> {
        #[cfg(test)]
        {
            let _ = (pml4_phys, virtual_addr);
            None
        }
        #[cfg(not(test))]
        {
            if pml4_phys == 0 || !pmm::is_valid_ram_range(pml4_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pml4_idx = ((virtual_addr >> 39) & 0x1FF) as usize;
            let pdpt_idx = ((virtual_addr >> 30) & 0x1FF) as usize;
            let pd_idx = ((virtual_addr >> 21) & 0x1FF) as usize;
            let pt_idx = ((virtual_addr >> 12) & 0x1FF) as usize;

            let pml4 = pml4_phys as *const u64;
            let pml4_entry = *pml4.add(pml4_idx);
            if (pml4_entry & PAGE_PRESENT) == 0 {
                return None;
            }

            let pdpt_phys = pml4_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pdpt_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pdpt = pdpt_phys as *const u64;
            let pdpt_entry = *pdpt.add(pdpt_idx);
            if (pdpt_entry & PAGE_PRESENT) == 0 {
                return None;
            }
            if (pdpt_entry & PAGE_HUGE) != 0 {
                return Some((pdpt_entry, 3));
            }

            let pd_phys = pdpt_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pd_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pd = pd_phys as *const u64;
            let pd_entry = *pd.add(pd_idx);
            if (pd_entry & PAGE_PRESENT) == 0 {
                return None;
            }
            if (pd_entry & PAGE_HUGE) != 0 {
                return Some((pd_entry, 2));
            }

            let pt_phys = pd_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pt_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pt = pt_phys as *const u64;
            let pt_entry = *pt.add(pt_idx);
            if (pt_entry & PAGE_PRESENT) == 0 {
                return None;
            }

            Some((pt_entry, 1))
        }
    }

    /// Walks `pml4_phys` and returns the raw present page-table entry for `virtual_addr`.
    ///
    /// # Safety
    ///
    /// Under `#[cfg(not(test))]`, `pml4_phys` and every valid RAM page-table frame traversed
    /// during the walk must be identity-mapped and readable for 4096 bytes without concurrent
    /// modification or reclamation.
    pub unsafe fn get_pte_in_pml4(pml4_phys: u64, virtual_addr: u64) -> Option<u64> {
        get_pte_with_level_in_pml4(pml4_phys, virtual_addr).map(|(entry, _)| entry)
    }

    /// Walks `pml4_phys` and returns a mutable pointer to a present 4 KiB leaf PTE.
    ///
    /// # Safety
    ///
    /// Under `#[cfg(not(test))]`, `pml4_phys` and all traversed valid RAM page-table frames must
    /// be identity-mapped and readable, with the leaf page table writable. Callers dereferencing
    /// the returned `*mut u64` must uphold Rust aliasing rules and synchronize concurrent edits.
    pub unsafe fn get_pte_mut_in_pml4(pml4_phys: u64, virtual_addr: u64) -> Option<*mut u64> {
        #[cfg(test)]
        {
            let _ = (pml4_phys, virtual_addr);
            None
        }
        #[cfg(not(test))]
        {
            if pml4_phys == 0 || !pmm::is_valid_ram_range(pml4_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pml4_idx = ((virtual_addr >> 39) & 0x1FF) as usize;
            let pdpt_idx = ((virtual_addr >> 30) & 0x1FF) as usize;
            let pd_idx = ((virtual_addr >> 21) & 0x1FF) as usize;
            let pt_idx = ((virtual_addr >> 12) & 0x1FF) as usize;

            let pml4 = pml4_phys as *const u64;
            let pml4_entry = *pml4.add(pml4_idx);
            if (pml4_entry & PAGE_PRESENT) == 0 {
                return None;
            }

            let pdpt_phys = pml4_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pdpt_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pdpt = pdpt_phys as *const u64;
            let pdpt_entry = *pdpt.add(pdpt_idx);
            if (pdpt_entry & PAGE_PRESENT) == 0 || (pdpt_entry & PAGE_HUGE) != 0 {
                return None;
            }

            let pd_phys = pdpt_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pd_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pd = pd_phys as *const u64;
            let pd_entry = *pd.add(pd_idx);
            if (pd_entry & PAGE_PRESENT) == 0 || (pd_entry & PAGE_HUGE) != 0 {
                return None;
            }

            let pt_phys = pd_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pt_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pt = pt_phys as *mut u64;
            let pt_entry = *pt.add(pt_idx);
            if (pt_entry & PAGE_PRESENT) == 0 {
                return None;
            }

            Some(pt.add(pt_idx))
        }
    }

    /// Walks `pml4_phys` and returns a mutable pointer to a leaf PTE for `virtual_addr`,
    /// including non-present swap-marker entries.
    ///
    /// # Safety
    ///
    /// Under `#[cfg(not(test))]`, `pml4_phys` and all traversed valid RAM page-table frames must
    /// be identity-mapped and writable while callers synchronize concurrent edits.
    pub unsafe fn get_pte_entry_mut_in_pml4(pml4_phys: u64, virtual_addr: u64) -> Option<*mut u64> {
        #[cfg(test)]
        {
            let _ = (pml4_phys, virtual_addr);
            None
        }
        #[cfg(not(test))]
        {
            if pml4_phys == 0 || !pmm::is_valid_ram_range(pml4_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pml4_idx = ((virtual_addr >> 39) & 0x1FF) as usize;
            let pdpt_idx = ((virtual_addr >> 30) & 0x1FF) as usize;
            let pd_idx = ((virtual_addr >> 21) & 0x1FF) as usize;
            let pt_idx = ((virtual_addr >> 12) & 0x1FF) as usize;

            let pml4 = pml4_phys as *const u64;
            let pml4_entry = *pml4.add(pml4_idx);
            if (pml4_entry & PAGE_PRESENT) == 0 {
                return None;
            }
            let pdpt_phys = pml4_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pdpt_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pdpt = pdpt_phys as *const u64;
            let pdpt_entry = *pdpt.add(pdpt_idx);
            if (pdpt_entry & PAGE_PRESENT) == 0 || (pdpt_entry & PAGE_HUGE) != 0 {
                return None;
            }
            let pd_phys = pdpt_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pd_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pd = pd_phys as *const u64;
            let pd_entry = *pd.add(pd_idx);
            if (pd_entry & PAGE_PRESENT) == 0 || (pd_entry & PAGE_HUGE) != 0 {
                return None;
            }
            let pt_phys = pd_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pt_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pt = pt_phys as *mut u64;
            Some(pt.add(pt_idx))
        }
    }

    /// Returns whether `virtual_addr` resolves to a present entry in `pml4_phys`.
    ///
    /// # Safety
    ///
    /// Under `#[cfg(not(test))]`, `pml4_phys` and all traversed valid RAM page-table frames must
    /// be identity-mapped and readable without concurrent mutation or reclamation.
    pub unsafe fn is_page_mapped_in_pml4(pml4_phys: u64, virtual_addr: u64) -> bool {
        get_pte_in_pml4(pml4_phys, virtual_addr).is_some()
    }

    /// Translates `virtual_addr` to its mapped physical address in `pml4_phys`.
    ///
    /// # Safety
    ///
    /// Under `#[cfg(not(test))]`, `pml4_phys` and every valid RAM page-table frame traversed
    /// during the walk must be identity-mapped and readable for 4096 bytes without concurrent
    /// modification or reclamation.
    pub unsafe fn get_phys_addr_in_pml4(pml4_phys: u64, virtual_addr: u64) -> Option<u64> {
        #[cfg(test)]
        {
            let _ = (pml4_phys, virtual_addr);
            None
        }
        #[cfg(not(test))]
        {
            if pml4_phys == 0 || !pmm::is_valid_ram_range(pml4_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pml4_idx = ((virtual_addr >> 39) & 0x1FF) as usize;
            let pdpt_idx = ((virtual_addr >> 30) & 0x1FF) as usize;
            let pd_idx = ((virtual_addr >> 21) & 0x1FF) as usize;
            let pt_idx = ((virtual_addr >> 12) & 0x1FF) as usize;

            let pml4 = pml4_phys as *const u64;
            let pml4_entry = *pml4.add(pml4_idx);
            if (pml4_entry & PAGE_PRESENT) == 0 {
                return None;
            }

            let pdpt_phys = pml4_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pdpt_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pdpt = pdpt_phys as *const u64;
            let pdpt_entry = *pdpt.add(pdpt_idx);
            if (pdpt_entry & PAGE_PRESENT) == 0 {
                return None;
            }
            if (pdpt_entry & PAGE_HUGE) != 0 {
                return Some(translate_pte_to_phys(pdpt_entry, virtual_addr, 3));
            }

            let pd_phys = pdpt_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pd_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pd = pd_phys as *const u64;
            let pd_entry = *pd.add(pd_idx);
            if (pd_entry & PAGE_PRESENT) == 0 {
                return None;
            }
            if (pd_entry & PAGE_HUGE) != 0 {
                return Some(translate_pte_to_phys(pd_entry, virtual_addr, 2));
            }

            let pt_phys = pd_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pt_phys, pmm::PAGE_SIZE) {
                return None;
            }
            let pt = pt_phys as *const u64;
            let pt_entry = *pt.add(pt_idx);
            if (pt_entry & PAGE_PRESENT) == 0 {
                return None;
            }

            Some(translate_pte_to_phys(pt_entry, virtual_addr, 1))
        }
    }

    /// Translates `virtual_addr` to its physical address in the active PML4.
    ///
    /// # Safety
    ///
    /// Reading `CR3` via `active_pml4()` must be valid in the current privilege level. Under
    /// `#[cfg(not(test))]`, the active PML4 and traversed valid RAM page-table frames must be
    /// identity-mapped and readable without concurrent mutation.
    pub unsafe fn get_phys_addr(virtual_addr: u64) -> Option<u64> {
        get_phys_addr_in_pml4(active_pml4(), virtual_addr)
    }
}

pub use self::entry::*;
pub use self::walk::*;
