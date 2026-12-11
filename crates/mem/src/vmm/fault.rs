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

//! Page fault exception handler and lazy demand paging dispatch.

pub mod handler {
    use core::sync::atomic::{AtomicUsize, Ordering};

    use super::super::area::{
        find_active_vma, get_file_read_hook, PROT_EXEC, PROT_READ, PROT_WRITE,
    };
    use super::super::mapping::map_page;
    #[cfg(target_arch = "x86_64")]
    use super::super::table::PAGE_NO_EXECUTE;
    use super::super::table::{
        active_pml4, get_pte_mut_in_pml4, PAGE_COW, PAGE_PRESENT, PAGE_USER, PAGE_WRITABLE,
        PTE_ADDR_MASK,
    };
    use crate::pmm;
    use keira_arch::cpu::invlpg;
    use keira_core::sync::{IrqSpinLock, LockRank};

    static COW_FAULT_LOCK: IrqSpinLock = IrqSpinLock::with_rank(LockRank::None);

    #[cfg(target_arch = "x86")]
    pub const USER_STACK_TOP: u64 = 0x07FFF000;
    #[cfg(target_arch = "x86")]
    pub const USER_STACK_BOTTOM: u64 = 0x07F80000;

    #[cfg(target_arch = "x86_64")]
    pub const USER_STACK_TOP: u64 = 0x7FFFFFE00000;
    #[cfg(target_arch = "x86_64")]
    pub const USER_STACK_BOTTOM: u64 = 0x7FFFFFD80000;

    pub static TOTAL_PAGE_FAULTS: AtomicUsize = AtomicUsize::new(0);

    pub static COW_FAULTS: AtomicUsize = AtomicUsize::new(0);

    pub static COW_IN_PLACE_PROMOTIONS: AtomicUsize = AtomicUsize::new(0);

    pub static COW_REPLICATIONS: AtomicUsize = AtomicUsize::new(0);

    pub static STACK_GROWTH_FAULTS: AtomicUsize = AtomicUsize::new(0);

    pub static DEMAND_PAGING_FAULTS: AtomicUsize = AtomicUsize::new(0);

    pub static PROTECTION_VIOLATIONS: AtomicUsize = AtomicUsize::new(0);

    pub static TLB_INVLPG_COUNT: AtomicUsize = AtomicUsize::new(0);

    pub fn vmm_get_fault_stats() -> (u64, u64, u64, u64, u64, u64) {
        (
            TOTAL_PAGE_FAULTS.load(Ordering::Relaxed) as u64,
            COW_FAULTS.load(Ordering::Relaxed) as u64,
            STACK_GROWTH_FAULTS.load(Ordering::Relaxed) as u64,
            DEMAND_PAGING_FAULTS.load(Ordering::Relaxed) as u64,
            PROTECTION_VIOLATIONS.load(Ordering::Relaxed) as u64,
            TLB_INVLPG_COUNT.load(Ordering::Relaxed) as u64,
        )
    }

    pub fn vmm_get_cow_stats() -> (u64, u64, u64, u64) {
        (
            pmm::active_shared_frames() as u64,
            pmm::peak_shared_frames() as u64,
            COW_REPLICATIONS.load(Ordering::Relaxed) as u64,
            COW_IN_PLACE_PROMOTIONS.load(Ordering::Relaxed) as u64,
        )
    }

    /// Dispatches a `#PF` exception for CoW promotion, stack growth or demand paging.
    ///
    /// # Safety
    ///
    /// Must execute against the faulting task's active `CR3` (`active_pml4()`), with page
    /// tables and allocated PMM frames identity-mapped and writable. For CoW replication, the
    /// faulting page (`cr2 & !(PAGE_SIZE - 1)`) must be readable for `PAGE_SIZE` bytes. Callers
    /// must also synchronize concurrent mutations to active page tables and `VMA_TABLE`.
    pub unsafe fn handle_page_fault(cr2: u64, error_code: u64, rsp: u64) -> bool {
        TOTAL_PAGE_FAULTS.fetch_add(1, Ordering::Relaxed);

        let pml4 = active_pml4();
        let is_present = (error_code & 1) != 0;
        let is_write = (error_code & 2) != 0;
        let is_instruction = (error_code & 16) != 0;

        let fault_page = cr2 & !(pmm::PAGE_SIZE - 1);
        if fault_page == 0 {
            PROTECTION_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
            return false;
        }

        if is_present && is_write {
            if let Some(vma) = find_active_vma(pml4, fault_page) {
                if (vma.prot & PROT_WRITE) == 0 {
                    PROTECTION_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
                    return false;
                }
            }
            let cow_guard = COW_FAULT_LOCK.lock();
            if let Some(pte_ptr) = get_pte_mut_in_pml4(pml4, fault_page) {
                let pte = *pte_ptr;
                if (pte & PAGE_COW) != 0 {
                    let old_frame = pte & PTE_ADDR_MASK;
                    if pmm::frame_refcount(old_frame) <= 1 {
                        *pte_ptr = (pte & !PAGE_COW) | PAGE_WRITABLE;
                        drop(cow_guard);
                        COW_FAULTS.fetch_add(1, Ordering::Relaxed);
                        COW_IN_PLACE_PROMOTIONS.fetch_add(1, Ordering::Relaxed);
                        TLB_INVLPG_COUNT.fetch_add(1, Ordering::Relaxed);
                        keira_arch::interrupts::smp::tlb_shootdown(fault_page);
                        return true;
                    } else if let Some(new_frame) = pmm::alloc_frame() {
                        let src_ptr = fault_page as *const u8;
                        let dst_ptr = new_frame as *mut u8;
                        core::ptr::copy_nonoverlapping(src_ptr, dst_ptr, pmm::PAGE_SIZE as usize);

                        *pte_ptr = (new_frame & PTE_ADDR_MASK)
                            | (pte & !(PTE_ADDR_MASK | PAGE_COW))
                            | PAGE_WRITABLE;

                        drop(cow_guard);
                        keira_arch::interrupts::smp::tlb_shootdown(fault_page);
                        pmm::release_frame(old_frame);

                        COW_FAULTS.fetch_add(1, Ordering::Relaxed);
                        COW_REPLICATIONS.fetch_add(1, Ordering::Relaxed);
                        TLB_INVLPG_COUNT.fetch_add(1, Ordering::Relaxed);
                        return true;
                    }
                } else if (pte & PAGE_WRITABLE) != 0 {
                    // Another CLONE_VM thread already resolved CoW on this page: refresh local TLB
                    drop(cow_guard);
                    invlpg(fault_page as usize);
                    return true;
                }
            } else {
                drop(cow_guard);
            }
            PROTECTION_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
            return false;
        }

        if is_present {
            PROTECTION_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
            return false;
        }

        let is_stack_fault = (USER_STACK_BOTTOM..USER_STACK_TOP).contains(&cr2)
            && (cr2 >= rsp.saturating_sub(256) || rsp >= USER_STACK_BOTTOM);

        if is_stack_fault {
            if let Some(frame) = pmm::alloc_frame() {
                core::ptr::write_bytes(frame as *mut u8, 0, pmm::PAGE_SIZE as usize);

                #[cfg(target_arch = "x86_64")]
                let flags = PAGE_PRESENT | PAGE_WRITABLE | PAGE_USER | PAGE_NO_EXECUTE;
                #[cfg(not(target_arch = "x86_64"))]
                let flags = PAGE_PRESENT | PAGE_WRITABLE | PAGE_USER;
                if map_page(fault_page, frame, flags).is_ok() {
                    STACK_GROWTH_FAULTS.fetch_add(1, Ordering::Relaxed);
                    TLB_INVLPG_COUNT.fetch_add(1, Ordering::Relaxed);
                    invlpg(fault_page as usize);
                    return true;
                } else {
                    pmm::free_frame(frame);
                }
            }
            PROTECTION_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
            return false;
        }

        if let Some(vma) = find_active_vma(pml4, cr2) {
            if is_write && (vma.prot & PROT_WRITE) == 0 {
                PROTECTION_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
                return false;
            }
            if is_instruction && (vma.prot & PROT_EXEC) == 0 {
                PROTECTION_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
                return false;
            }
            if !is_write && !is_instruction && (vma.prot & (PROT_READ | PROT_EXEC)) == 0 {
                PROTECTION_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
                return false;
            }

            if let Some(frame) = pmm::alloc_frame() {
                core::ptr::write_bytes(frame as *mut u8, 0, pmm::PAGE_SIZE as usize);

                if vma.file_backed {
                    if let (Some(read_fn), Some(path)) = (get_file_read_hook(), vma.file_path_str())
                    {
                        let page_delta = fault_page - vma.start;
                        let file_offset = vma.file_offset + page_delta;
                        if file_offset < vma.file_size {
                            let to_read =
                                core::cmp::min(pmm::PAGE_SIZE, vma.file_size - file_offset)
                                    as usize;
                            let dst_slice =
                                core::slice::from_raw_parts_mut(frame as *mut u8, to_read);
                            let _ = read_fn(path, file_offset, dst_slice);
                        }
                    }
                }

                let mut flags = PAGE_PRESENT | PAGE_USER;
                if (vma.prot & PROT_WRITE) != 0 {
                    flags |= PAGE_WRITABLE;
                }
                #[cfg(target_arch = "x86_64")]
                if (vma.prot & PROT_EXEC) == 0 {
                    flags |= PAGE_NO_EXECUTE;
                }

                if map_page(fault_page, frame, flags).is_ok() {
                    DEMAND_PAGING_FAULTS.fetch_add(1, Ordering::Relaxed);
                    TLB_INVLPG_COUNT.fetch_add(1, Ordering::Relaxed);
                    invlpg(fault_page as usize);
                    return true;
                } else {
                    pmm::free_frame(frame);
                }
            }
        }

        PROTECTION_VIOLATIONS.fetch_add(1, Ordering::Relaxed);
        false
    }
}

pub use self::handler::*;
