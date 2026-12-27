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

//! Address space cloning and page-table deep copy routines.

pub mod address_space {
    use super::super::area::clone_vmas_for_pml4;
    use super::super::mapping::map_page_in_pml4;
    use super::super::reclaim::free_user_pages;
    use super::super::table::{
        active_pml4, boot_pml4, switch_address_space, PAGE_COW, PAGE_HUGE, PAGE_NO_EXECUTE,
        PAGE_PRESENT, PAGE_USER, PAGE_WRITABLE, PTE_ADDR_MASK,
    };
    #[cfg(all(not(test), target_arch = "x86_64"))]
    use super::super::table::{
        get_pte_entry_mut_in_pml4, is_swap_pte, make_swap_pte, swap_pte_slot,
    };
    use crate::pmm;
    use keira_arch::cpu::invlpg;
    use keira_arch::interrupts::smp::tlb_shootdown;

    /// Allocates a new PML4 populated with kernel higher-half and early identity mappings.
    ///
    /// # Safety
    ///
    /// `boot_pml4()` must return a valid, readable, 4 KiB-aligned PML4 physical address whose
    /// entry 0 references a valid PDPT when present. Frames allocated by `pmm::alloc_frame()`
    /// must be identity-mapped and writable for 4096 bytes without concurrent boot table edits.
    pub unsafe fn clone_kernel_pml4() -> Result<u64, &'static str> {
        let boot_pml4_phys = boot_pml4();
        let boot_pml4 = boot_pml4_phys as *const u64;

        let new_pml4_phys = pmm::alloc_frame().ok_or("Out of memory for new PML4")?;
        let new_pml4 = new_pml4_phys as *mut u64;
        core::ptr::write_bytes(new_pml4 as *mut u8, 0, 4096);

        let boot_pml4_0 = *boot_pml4;
        if (boot_pml4_0 & PAGE_PRESENT) == 0 {
            pmm::free_frame(new_pml4_phys);
            return Err("Boot PML4[0] is not present");
        }

        let boot_pdpt_phys = boot_pml4_0 & PTE_ADDR_MASK;
        let boot_pdpt = boot_pdpt_phys as *const u64;

        let new_pdpt_phys = match pmm::alloc_frame() {
            Some(p) => p,
            None => {
                pmm::free_frame(new_pml4_phys);
                return Err("Out of memory for new PDPT");
            }
        };
        let new_pdpt = new_pdpt_phys as *mut u64;
        core::ptr::write_bytes(new_pdpt as *mut u8, 0, 4096);

        *new_pdpt.add(0) = (*boot_pdpt.add(0)) & !PAGE_USER;
        *new_pdpt.add(3) = (*boot_pdpt.add(3)) & !PAGE_USER;

        *new_pml4 = (new_pdpt_phys & PTE_ADDR_MASK) | PAGE_PRESENT | PAGE_WRITABLE | PAGE_USER;

        for i in 256..512 {
            let entry = *boot_pml4.add(i);
            if (entry & PAGE_PRESENT) != 0 {
                *new_pml4.add(i) = entry;
            }
        }

        Ok(new_pml4_phys)
    }

    /// Duplicates a parent software swap PTE into a new slot for the child address space.
    ///
    /// The child receives its own copy of the swapped page rather than sharing the slot with
    /// the parent so tearing down either address space releases only its own swap slot.
    ///
    /// # Safety
    ///
    /// `parent_pte` must be a software swap marker for a readable parent slot, the swap backend
    /// must be active and `child_pml4_phys` must be a valid page-table root.
    #[cfg(all(not(test), target_arch = "x86_64"))]
    unsafe fn duplicate_swap_pte_for_child(
        parent_pte: u64,
        child_pml4_phys: u64,
        vaddr: u64,
    ) -> Result<(), &'static str> {
        let old_slot = swap_pte_slot(parent_pte);
        let new_slot = crate::swap::alloc_swap_slot()
            .ok_or("Swap slots exhausted while cloning a swapped page")?;

        let mut page = [0u8; 4096];
        if crate::swap::read_swap_page(old_slot, &mut page).is_err() {
            let _ = crate::swap::free_swap_slot(new_slot);
            return Err("Failed to read parent swap page during clone");
        }
        if crate::swap::write_swap_page(new_slot, &page).is_err() {
            let _ = crate::swap::free_swap_slot(new_slot);
            return Err("Failed to write child swap page during clone");
        }

        let placeholder = match pmm::alloc_frame() {
            Some(f) => f,
            None => {
                let _ = crate::swap::free_swap_slot(new_slot);
                return Err("Out of memory while cloning a swapped page");
            }
        };
        if let Err(e) = map_page_in_pml4(
            child_pml4_phys,
            vaddr,
            placeholder,
            PAGE_PRESENT | PAGE_USER | PAGE_WRITABLE,
        ) {
            pmm::free_frame(placeholder);
            let _ = crate::swap::free_swap_slot(new_slot);
            return Err(e);
        }
        if let Some(pte_ptr) = get_pte_entry_mut_in_pml4(child_pml4_phys, vaddr) {
            *pte_ptr = make_swap_pte(new_slot as u64, parent_pte);
            pmm::free_frame(placeholder);
            Ok(())
        } else {
            let _ = crate::swap::free_swap_slot(new_slot);
            Err("Failed to locate child PTE for swap marker")
        }
    }

    /// Deep-copies all user-space 4 KiB pages and VMA descriptors from a parent PML4.
    ///
    /// # Safety
    ///
    /// `parent_pml4_phys` must be a valid, page-aligned, readable PML4 physical address with
    /// valid kernel higher-half mappings compatible with `switch_address_space`. All valid RAM
    /// frames in `parent_pml4_phys` and newly allocated child frames must be identity-mapped for
    /// 4096-byte reads and writes without concurrent page-table or `VMA_TABLE` mutations.
    pub unsafe fn clone_user_address_space(parent_pml4_phys: u64) -> Result<u64, &'static str> {
        let child_pml4_phys = clone_kernel_pml4()?;

        let current_pml4 = active_pml4();
        switch_address_space(parent_pml4_phys);

        let parent_pml4 = parent_pml4_phys as *const u64;

        for pml4_idx in 0..256 {
            let pml4_entry = *parent_pml4.add(pml4_idx);
            if (pml4_entry & PAGE_PRESENT) == 0 {
                continue;
            }

            if pml4_idx > 0 && (pml4_entry & PAGE_USER) == 0 {
                continue;
            }

            let pdpt_phys = pml4_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pdpt_phys, pmm::PAGE_SIZE) {
                continue;
            }
            let pdpt = pdpt_phys as *const u64;

            for pdpt_idx in 0..512 {
                if pml4_idx == 0 && (pdpt_idx == 0 || pdpt_idx == 3) {
                    continue;
                }

                let pdpt_entry = *pdpt.add(pdpt_idx);
                if (pdpt_entry & PAGE_PRESENT) == 0 || (pdpt_entry & PAGE_USER) == 0 {
                    continue;
                }

                if (pdpt_entry & PAGE_HUGE) != 0 {
                    continue;
                }

                let pd_phys = pdpt_entry & PTE_ADDR_MASK;
                if !pmm::is_valid_ram_range(pd_phys, pmm::PAGE_SIZE) {
                    continue;
                }
                let pd = pd_phys as *const u64;

                for pd_idx in 0..512 {
                    let pd_entry = *pd.add(pd_idx);
                    if (pd_entry & PAGE_PRESENT) == 0 || (pd_entry & PAGE_USER) == 0 {
                        continue;
                    }

                    if (pd_entry & PAGE_HUGE) != 0 {
                        continue;
                    }

                    let pt_phys = pd_entry & PTE_ADDR_MASK;
                    if !pmm::is_valid_ram_range(pt_phys, pmm::PAGE_SIZE) {
                        continue;
                    }
                    let pt = pt_phys as *const u64;

                    for pt_idx in 0..512 {
                        let pt_entry = *pt.add(pt_idx);

                        let mut vaddr = 0u64;
                        vaddr |= (pml4_idx as u64) << 39;
                        vaddr |= (pdpt_idx as u64) << 30;
                        vaddr |= (pd_idx as u64) << 21;
                        vaddr |= (pt_idx as u64) << 12;

                        #[cfg(all(not(test), target_arch = "x86_64"))]
                        if is_swap_pte(pt_entry) {
                            if let Err(e) =
                                duplicate_swap_pte_for_child(pt_entry, child_pml4_phys, vaddr)
                            {
                                switch_address_space(current_pml4);
                                free_user_pages(child_pml4_phys, 0x0000_7FFF_FFFF_FFFF);
                                return Err(e);
                            }
                            continue;
                        }

                        if (pt_entry & PAGE_PRESENT) == 0 || (pt_entry & PAGE_USER) == 0 {
                            continue;
                        }

                        let phys_frame = pt_entry & PTE_ADDR_MASK;
                        if !pmm::is_valid_ram_range(phys_frame, pmm::PAGE_SIZE) {
                            continue;
                        }

                        let child_frame = match pmm::alloc_frame() {
                            Some(f) => f,
                            None => {
                                switch_address_space(current_pml4);
                                free_user_pages(child_pml4_phys, 0x0000_7FFF_FFFF_FFFF);
                                return Err("Out of memory for child user page frame");
                            }
                        };

                        core::ptr::copy_nonoverlapping(
                            phys_frame as *const u8,
                            child_frame as *mut u8,
                            4096,
                        );

                        if let Err(e) = map_page_in_pml4(
                            child_pml4_phys,
                            vaddr,
                            child_frame,
                            pt_entry & (PAGE_USER | PAGE_WRITABLE | PAGE_NO_EXECUTE | PAGE_PRESENT),
                        ) {
                            pmm::free_frame(child_frame);
                            switch_address_space(current_pml4);
                            free_user_pages(child_pml4_phys, 0x0000_7FFF_FFFF_FFFF);
                            return Err(e);
                        }
                    }
                }
            }
        }

        switch_address_space(current_pml4);
        tlb_shootdown(0);
        if let Err(e) = clone_vmas_for_pml4(parent_pml4_phys, child_pml4_phys) {
            free_user_pages(child_pml4_phys, 0x0000_7FFF_FFFF_FFFF);
            return Err(e);
        }
        Ok(child_pml4_phys)
    }

    /// Clones a user address space using copy-on-write page sharing and VMA duplication.
    ///
    /// # Safety
    ///
    /// `parent_pml4_phys` must be a valid, page-aligned, identity-mapped PML4 physical address
    /// safe for `switch_address_space` whose page-table frames are readable and writable. Callers
    /// must synchronize against concurrent modifications to `parent_pml4_phys` and `VMA_TABLE`.
    pub unsafe fn clone_user_address_space_cow(parent_pml4_phys: u64) -> Result<u64, &'static str> {
        let child_pml4_phys = clone_kernel_pml4()?;

        let current_pml4 = active_pml4();
        switch_address_space(parent_pml4_phys);

        let parent_pml4 = parent_pml4_phys as *mut u64;

        for pml4_idx in 0..256 {
            let pml4_entry = *parent_pml4.add(pml4_idx);
            if (pml4_entry & PAGE_PRESENT) == 0 {
                continue;
            }

            if pml4_idx > 0 && (pml4_entry & PAGE_USER) == 0 {
                continue;
            }

            let pdpt_phys = pml4_entry & PTE_ADDR_MASK;
            if !pmm::is_valid_ram_range(pdpt_phys, pmm::PAGE_SIZE) {
                continue;
            }
            let pdpt = pdpt_phys as *mut u64;

            for pdpt_idx in 0..512 {
                if pml4_idx == 0 && (pdpt_idx == 0 || pdpt_idx == 3) {
                    continue;
                }

                let pdpt_entry = *pdpt.add(pdpt_idx);
                if (pdpt_entry & PAGE_PRESENT) == 0 || (pdpt_entry & PAGE_USER) == 0 {
                    continue;
                }

                if (pdpt_entry & PAGE_HUGE) != 0 {
                    continue;
                }

                let pd_phys = pdpt_entry & PTE_ADDR_MASK;
                if !pmm::is_valid_ram_range(pd_phys, pmm::PAGE_SIZE) {
                    continue;
                }
                let pd = pd_phys as *mut u64;

                for pd_idx in 0..512 {
                    let pd_entry = *pd.add(pd_idx);
                    if (pd_entry & PAGE_PRESENT) == 0 || (pd_entry & PAGE_USER) == 0 {
                        continue;
                    }

                    if (pd_entry & PAGE_HUGE) != 0 {
                        continue;
                    }

                    let pt_phys = pd_entry & PTE_ADDR_MASK;
                    if !pmm::is_valid_ram_range(pt_phys, pmm::PAGE_SIZE) {
                        continue;
                    }
                    let pt = pt_phys as *mut u64;

                    for pt_idx in 0..512 {
                        let pt_entry = *pt.add(pt_idx);

                        let mut vaddr = 0u64;
                        vaddr |= (pml4_idx as u64) << 39;
                        vaddr |= (pdpt_idx as u64) << 30;
                        vaddr |= (pd_idx as u64) << 21;
                        vaddr |= (pt_idx as u64) << 12;

                        #[cfg(all(not(test), target_arch = "x86_64"))]
                        if is_swap_pte(pt_entry) {
                            if let Err(e) =
                                duplicate_swap_pte_for_child(pt_entry, child_pml4_phys, vaddr)
                            {
                                switch_address_space(current_pml4);
                                free_user_pages(child_pml4_phys, 0x0000_7FFF_FFFF_FFFF);
                                return Err(e);
                            }
                            continue;
                        }

                        if (pt_entry & PAGE_PRESENT) == 0 || (pt_entry & PAGE_USER) == 0 {
                            continue;
                        }

                        let phys_frame = pt_entry & PTE_ADDR_MASK;
                        if !pmm::is_valid_ram_range(phys_frame, pmm::PAGE_SIZE) {
                            continue;
                        }

                        let (child_flags, parent_flags) =
                            if (pt_entry & PAGE_WRITABLE) != 0 || (pt_entry & PAGE_COW) != 0 {
                                let base_flags = (pt_entry
                                    & (PAGE_USER | PAGE_NO_EXECUTE | PAGE_PRESENT))
                                    | PAGE_COW;
                                (base_flags, (pt_entry & !PAGE_WRITABLE) | PAGE_COW)
                            } else {
                                (
                                    pt_entry & (PAGE_USER | PAGE_NO_EXECUTE | PAGE_PRESENT),
                                    pt_entry,
                                )
                            };

                        // Retain physical frame reference before publishing CoW PTEs
                        if pmm::retain_frame(phys_frame) == 0 {
                            switch_address_space(current_pml4);
                            free_user_pages(child_pml4_phys, 0x0000_7FFF_FFFF_FFFF);
                            return Err("CoW frame reference table saturated");
                        }

                        // Update parent PTE and flush TLB
                        *pt.add(pt_idx) = parent_flags;
                        invlpg(vaddr as usize);

                        // Map frame into child PML4
                        if let Err(e) =
                            map_page_in_pml4(child_pml4_phys, vaddr, phys_frame, child_flags)
                        {
                            pmm::release_frame(phys_frame);
                            switch_address_space(current_pml4);
                            free_user_pages(child_pml4_phys, 0x0000_7FFF_FFFF_FFFF);
                            return Err(e);
                        }
                    }
                }
            }
        }

        switch_address_space(current_pml4);
        tlb_shootdown(0);
        if let Err(e) = clone_vmas_for_pml4(parent_pml4_phys, child_pml4_phys) {
            free_user_pages(child_pml4_phys, 0x0000_7FFF_FFFF_FFFF);
            return Err(e);
        }
        Ok(child_pml4_phys)
    }
}

pub use self::address_space::*;
