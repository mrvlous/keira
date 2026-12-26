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

//! Virtual Memory Area (VMA) allocation, memory map descriptors and operations.

pub mod descriptor {
    pub const PROT_NONE: u32 = 0;

    pub const PROT_READ: u32 = 1 << 0;

    pub const PROT_WRITE: u32 = 1 << 1;

    pub const PROT_EXEC: u32 = 1 << 2;

    pub const SUPPORTED_PROT: u32 = PROT_READ | PROT_WRITE | PROT_EXEC;

    pub const MAP_SHARED: u32 = 1 << 0;

    pub const MAP_PRIVATE: u32 = 1 << 1;

    pub const MAP_POPULATE: u32 = 1 << 3;

    pub const MAP_FIXED: u32 = 1 << 4;

    pub const MAP_ANONYMOUS: u32 = 1 << 5;

    pub const MS_ASYNC: u32 = 1;

    pub const MS_INVALIDATE: u32 = 2;

    pub const MS_SYNC: u32 = 4;

    #[cfg(target_arch = "x86")]
    pub const MMAP_START: u64 = 0x0400_0000;
    #[cfg(target_arch = "x86")]
    pub const MMAP_END: u64 = 0x0700_0000;

    #[cfg(not(target_arch = "x86"))]
    pub const MMAP_START: u64 = 0x5000_0000_0000;
    #[cfg(not(target_arch = "x86"))]
    pub const MMAP_END: u64 = 0x7000_0000_0000;

    pub const MAX_VMAS: usize = 64;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Vma {
        pub pml4_phys: u64,
        pub start: u64,
        pub end: u64,
        pub prot: u32,
        pub flags: u32,
        pub is_active: bool,
        pub file_backed: bool,
        pub file_path: [u8; 128],
        pub file_path_len: usize,
        pub file_offset: u64,
        pub file_size: u64,
    }

    impl Vma {
        /// Constructs a vacant, inactive VMA descriptor slot.
        pub const fn empty() -> Self {
            Self {
                pml4_phys: 0,
                start: 0,
                end: 0,
                prot: 0,
                flags: 0,
                is_active: false,
                file_backed: false,
                file_path: [0u8; 128],
                file_path_len: 0,
                file_offset: 0,
                file_size: 0,
            }
        }

        /// Constructs an active anonymous VMA spanning `[start, end)`.
        pub const fn new_anon(pml4_phys: u64, start: u64, end: u64, prot: u32, flags: u32) -> Self {
            Self {
                pml4_phys,
                start,
                end,
                prot,
                flags,
                is_active: true,
                file_backed: false,
                file_path: [0u8; 128],
                file_path_len: 0,
                file_offset: 0,
                file_size: 0,
            }
        }

        /// Retrieves the UTF-8 file path string if this VMA is file-backed.
        pub fn file_path_str(&self) -> Option<&str> {
            if !self.file_backed || self.file_path_len == 0 || self.file_path_len > 128 {
                None
            } else {
                core::str::from_utf8(&self.file_path[..self.file_path_len]).ok()
            }
        }
    }
}

pub mod hooks {
    pub type FileReadHook =
        fn(path: &str, offset: u64, buf: &mut [u8]) -> Result<usize, &'static str>;

    pub type FileSyncHook = fn(path: &str, offset: u64, buf: &[u8]) -> Result<usize, &'static str>;

    pub(crate) static mut FILE_READ_HOOK: Option<FileReadHook> = None;
    pub(crate) static mut FILE_SYNC_HOOK: Option<FileSyncHook> = None;

    pub fn register_file_backing_hooks(read_hook: FileReadHook, sync_hook: FileSyncHook) {
        // SAFETY: Called once during single-core storage initialization before concurrent VMA use.
        unsafe {
            FILE_READ_HOOK = Some(read_hook);
            FILE_SYNC_HOOK = Some(sync_hook);
        }
    }

    pub fn get_file_read_hook() -> Option<FileReadHook> {
        // SAFETY: `FILE_READ_HOOK` is registered once at boot before concurrent VMA readers run.
        unsafe { FILE_READ_HOOK }
    }

    pub fn get_file_sync_hook() -> Option<FileSyncHook> {
        // SAFETY: `FILE_SYNC_HOOK` is registered once at boot before concurrent VMA readers run.
        unsafe { FILE_SYNC_HOOK }
    }
}

pub mod invariants {
    use super::super::table::{
        get_pte_in_pml4, PAGE_NO_EXECUTE, PAGE_PRESENT, PAGE_USER, PAGE_WRITABLE,
    };
    #[cfg(not(test))]
    use super::super::table::{PAGE_HUGE, PTE_ADDR_MASK};
    #[cfg(not(test))]
    use super::descriptor::{MMAP_END, MMAP_START};
    use super::descriptor::{PROT_EXEC, PROT_WRITE};
    use super::table::VMA_TABLE;
    use crate::pmm;

    /// Verifies consistency between active VMA permissions and page-table mappings.
    ///
    /// # Safety
    ///
    /// Callers must ensure `VMA_TABLE` is not concurrently mutated. When `pml4_phys` is
    /// non-zero under `#[cfg(not(test))]`, `pml4_phys` and every present page-table frame in
    /// `pml4[1..256]` (and any tables traversed by `get_pte_in_pml4`) must be valid,
    /// page-aligned, identity-mapped and readable for 4096 bytes.
    pub unsafe fn verify_vma_pte_invariants(pml4_phys: u64) -> Result<(), &'static str> {
        if pml4_phys == 0 {
            return Ok(());
        }

        for vma in VMA_TABLE.iter() {
            if vma.is_active && vma.pml4_phys == pml4_phys {
                let mut vaddr = vma.start;
                while vaddr < vma.end {
                    if let Some(pte) = get_pte_in_pml4(pml4_phys, vaddr) {
                        if (pte & PAGE_PRESENT) != 0 {
                            if (pte & PAGE_USER) == 0 {
                                return Err("VMA invariant violation: PTE missing PAGE_USER flag");
                            }
                            if (vma.prot & PROT_WRITE) != 0 && (pte & PAGE_WRITABLE) == 0 {
                                return Err(
                                    "VMA invariant violation: Writable VMA has non-writable PTE",
                                );
                            }
                            if (vma.prot & PROT_WRITE) == 0 && (pte & PAGE_WRITABLE) != 0 {
                                return Err(
                                    "VMA invariant violation: Read-only VMA has writable PTE",
                                );
                            }
                            if (vma.prot & PROT_EXEC) == 0 && (pte & PAGE_NO_EXECUTE) == 0 {
                                return Err(
                                    "VMA invariant violation: Non-executable VMA has executable PTE",
                                );
                            }
                        }
                    }
                    vaddr += pmm::PAGE_SIZE;
                }
            }
        }

        #[cfg(not(test))]
        {
            let pml4 = pml4_phys as *const u64;

            for pml4_idx in 1..256 {
                let pml4_entry = *pml4.add(pml4_idx);
                if (pml4_entry & PAGE_PRESENT) == 0 {
                    continue;
                }
                let pdpt_phys = pml4_entry & PTE_ADDR_MASK;
                let pdpt = pdpt_phys as *const u64;

                for pdpt_idx in 0..512 {
                    let pdpt_entry = *pdpt.add(pdpt_idx);
                    if (pdpt_entry & PAGE_PRESENT) == 0 {
                        continue;
                    }
                    if (pdpt_entry & PAGE_HUGE) != 0 {
                        let page_start = ((pml4_idx as u64) << 39) | ((pdpt_idx as u64) << 30);
                        let page_end = page_start + 0x4000_0000;
                        if page_start < MMAP_END && page_end > MMAP_START {
                            let mut in_vma = false;
                            for v in VMA_TABLE.iter() {
                                if v.is_active
                                    && v.pml4_phys == pml4_phys
                                    && page_start < v.end
                                    && page_end > v.start
                                {
                                    in_vma = true;
                                    break;
                                }
                            }
                            if !in_vma {
                                return Err("VMA invariant violation: Orphan 1GB huge page overlaps mmap region without active VMA");
                            }
                        }
                        continue;
                    }

                    let pd_phys = pdpt_entry & PTE_ADDR_MASK;
                    let pd = pd_phys as *const u64;

                    for pd_idx in 0..512 {
                        let pd_entry = *pd.add(pd_idx);
                        if (pd_entry & PAGE_PRESENT) == 0 {
                            continue;
                        }
                        if (pd_entry & PAGE_HUGE) != 0 {
                            let page_start = ((pml4_idx as u64) << 39)
                                | ((pdpt_idx as u64) << 30)
                                | ((pd_idx as u64) << 21);
                            let page_end = page_start + 0x20_0000;
                            if page_start < MMAP_END && page_end > MMAP_START {
                                let mut in_vma = false;
                                for v in VMA_TABLE.iter() {
                                    if v.is_active
                                        && v.pml4_phys == pml4_phys
                                        && page_start < v.end
                                        && page_end > v.start
                                    {
                                        in_vma = true;
                                        break;
                                    }
                                }
                                if !in_vma {
                                    return Err("VMA invariant violation: Orphan 2MB huge page overlaps mmap region without active VMA");
                                }
                            }
                            continue;
                        }

                        let pt_phys = pd_entry & PTE_ADDR_MASK;
                        let pt = pt_phys as *const u64;

                        for pt_idx in 0..512 {
                            let pt_entry = *pt.add(pt_idx);
                            if (pt_entry & PAGE_PRESENT) != 0 && (pt_entry & PAGE_USER) != 0 {
                                let page_start = ((pml4_idx as u64) << 39)
                                    | ((pdpt_idx as u64) << 30)
                                    | ((pd_idx as u64) << 21)
                                    | ((pt_idx as u64) << 12);
                                let page_end = page_start + pmm::PAGE_SIZE;
                                if page_start < MMAP_END && page_end > MMAP_START {
                                    let mut in_vma = false;
                                    for v in VMA_TABLE.iter() {
                                        if v.is_active
                                            && v.pml4_phys == pml4_phys
                                            && page_start < v.end
                                            && page_end > v.start
                                        {
                                            in_vma = true;
                                            break;
                                        }
                                    }
                                    if !in_vma {
                                        return Err("VMA invariant violation: Orphan PTE exists in mmap region without active VMA");
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

pub mod table {
    use super::super::table::{USER_MAX_VADDR, USER_MIN_VADDR};
    use super::descriptor::{Vma, MAX_VMAS, MMAP_END, MMAP_START};

    pub static mut VMA_TABLE: [Vma; MAX_VMAS] = [Vma::empty(); MAX_VMAS];
    pub(crate) static VMA_LOCK: keira_core::sync::IrqSpinLock =
        keira_core::sync::IrqSpinLock::new();

    /// Deactivates all VMA entries associated with `pml4_phys`.
    ///
    /// # Safety
    ///
    /// Callers must hold exclusive access to global `VMA_TABLE` with no concurrent readers or
    /// writers.
    pub unsafe fn cleanup_vmas_for_pml4(pml4_phys: u64) {
        if pml4_phys == 0 && !cfg!(target_arch = "x86") {
            return;
        }
        let _guard = VMA_LOCK.lock();
        for vma in VMA_TABLE.iter_mut() {
            if vma.is_active && vma.pml4_phys == pml4_phys {
                vma.is_active = false;
            }
        }
    }

    /// Finds and returns a copy of the active VMA enclosing `addr` in `pml4_phys`.
    ///
    /// # Safety
    ///
    /// Callers must ensure `VMA_TABLE` is not concurrently mutated during the scan.
    pub unsafe fn find_active_vma(pml4_phys: u64, addr: u64) -> Option<Vma> {
        if pml4_phys == 0 && !cfg!(target_arch = "x86") {
            return None;
        }
        let _guard = VMA_LOCK.lock();
        for vma in VMA_TABLE.iter() {
            if vma.is_active && vma.pml4_phys == pml4_phys && (vma.start..vma.end).contains(&addr) {
                return Some(*vma);
            }
        }
        None
    }

    static mut MMAP_ASLR_OFFSET_HOOK: Option<fn() -> u64> = None;

    pub fn register_mmap_aslr_hook(hook: fn() -> u64) {
        // SAFETY: Registered once during scheduler initialization before user mmap calls.
        unsafe {
            MMAP_ASLR_OFFSET_HOOK = Some(hook);
        }
    }

    /// Searches `[MMAP_START, MMAP_END)` for a free virtual address range of `aligned_len` bytes.
    ///
    /// # Safety
    ///
    /// Callers must ensure `VMA_TABLE` and `MMAP_ASLR_OFFSET_HOOK` are not concurrently mutated
    /// during the search.
    pub unsafe fn find_free_mmap_range(cur_pml4: u64, aligned_len: u64) -> Option<u64> {
        let _guard = VMA_LOCK.lock();
        let offset = MMAP_ASLR_OFFSET_HOOK.map(|f| f()).unwrap_or(0);
        let start_candidate = match MMAP_START.checked_add(offset) {
            Some(s) if s < MMAP_END => s,
            _ => MMAP_START,
        };

        let mut candidate = start_candidate;
        let mut wrapped = false;

        loop {
            let end = candidate.checked_add(aligned_len)?;
            if end > MMAP_END {
                if !wrapped && start_candidate > MMAP_START {
                    candidate = MMAP_START;
                    wrapped = true;
                    continue;
                }
                return None;
            }

            let mut collision = false;
            for vma in VMA_TABLE.iter() {
                if vma.is_active
                    && vma.pml4_phys == cur_pml4
                    && candidate < vma.end
                    && end > vma.start
                {
                    candidate = vma.end;
                    collision = true;
                    break;
                }
            }

            if !collision {
                return Some(candidate);
            }
        }
    }

    /// Invokes `f` for each active VMA descriptor belonging to `pml4_phys` without stack copying.
    ///
    /// # Safety
    ///
    /// Callers must ensure `f` does not re-enter `VMA_TABLE` or acquire `VMA_LOCK`, as this
    /// function holds `VMA_LOCK` while yielding shared references.
    pub unsafe fn for_each_vma_for_pml4<F>(pml4_phys: u64, mut f: F)
    where
        F: FnMut(&Vma),
    {
        if pml4_phys == 0 && !cfg!(target_arch = "x86") {
            return;
        }
        let _guard = VMA_LOCK.lock();
        for vma in VMA_TABLE.iter() {
            if vma.is_active && vma.pml4_phys == pml4_phys {
                f(vma);
            }
        }
    }

    /// Copies active VMA descriptors for `pml4_phys` into `out_vmas` and returns the count.
    ///
    /// # Safety
    ///
    /// Callers must ensure `VMA_TABLE` is not concurrently mutated while reading entries.
    pub unsafe fn get_vmas_for_pml4(pml4_phys: u64, out_vmas: &mut [Vma]) -> usize {
        if pml4_phys == 0 && !cfg!(target_arch = "x86") {
            return 0;
        }
        let _guard = VMA_LOCK.lock();
        let mut count = 0;
        for vma in VMA_TABLE.iter() {
            if vma.is_active && vma.pml4_phys == pml4_phys && count < out_vmas.len() {
                out_vmas[count] = *vma;
                count += 1;
            }
        }
        count
    }

    /// Duplicates all active VMA entries from `parent_pml4` to `child_pml4`.
    ///
    /// # Safety
    ///
    /// Callers must hold exclusive access to global `VMA_TABLE` with no concurrent readers or
    /// writers.
    pub unsafe fn clone_vmas_for_pml4(
        parent_pml4: u64,
        child_pml4: u64,
    ) -> Result<(), &'static str> {
        if parent_pml4 == 0 || child_pml4 == 0 {
            return Ok(());
        }
        let _guard = VMA_LOCK.lock();
        let mut parent_indices = [0usize; MAX_VMAS];
        let mut parent_count = 0usize;
        for (idx, vma) in VMA_TABLE.iter().enumerate() {
            if vma.is_active && vma.pml4_phys == parent_pml4 {
                parent_indices[parent_count] = idx;
                parent_count += 1;
            }
        }
        for &idx in &parent_indices[..parent_count] {
            let vma = VMA_TABLE[idx];
            let mut slot = None;
            for (j, candidate) in VMA_TABLE.iter().enumerate() {
                if !candidate.is_active {
                    slot = Some(j);
                    break;
                }
            }
            let free_slot = slot.ok_or("Max VMA capacity reached during fork clone")?;
            let mut child_vma = vma;
            child_vma.pml4_phys = child_pml4;
            VMA_TABLE[free_slot] = child_vma;
        }
        Ok(())
    }

    /// Returns the total number of active entries in `VMA_TABLE`.
    ///
    /// # Safety
    ///
    /// Callers must ensure `VMA_TABLE` is not concurrently mutated during the count.
    pub unsafe fn total_active_vmas() -> usize {
        let _guard = VMA_LOCK.lock();
        let mut count = 0;
        for vma in VMA_TABLE.iter() {
            if vma.is_active {
                count += 1;
            }
        }
        count
    }

    pub fn validate_virt_addr_range(addr: u64, length: u64) -> Result<(), &'static str> {
        if length == 0 {
            return Ok(());
        }
        let end = match addr.checked_add(length) {
            Some(e) => e,
            None => return Err("Integer overflow in address calculation"),
        };
        if addr >= USER_MIN_VADDR && end <= USER_MAX_VADDR {
            Ok(())
        } else {
            Err("Address range resides outside user space boundaries")
        }
    }
}

pub mod ops {
    #[cfg(not(test))]
    use super::super::mapping::map_page;
    use super::super::mapping::{free_and_unmap_page, mprotect_page};
    #[cfg(target_arch = "x86_64")]
    use super::super::table::PAGE_NO_EXECUTE;
    use super::super::table::{
        active_pml4, is_page_mapped_in_pml4, PAGE_PRESENT, PAGE_USER, PAGE_WRITABLE,
    };
    #[cfg(not(test))]
    use super::super::table::{get_pte_mut_in_pml4, PAGE_DIRTY};
    use super::descriptor::*;
    use super::hooks::{FILE_READ_HOOK, FILE_SYNC_HOOK};
    use super::table::{
        find_active_vma, find_free_mmap_range, validate_virt_addr_range, VMA_LOCK, VMA_TABLE,
    };
    use crate::pmm;

    /// Zeroes a physical frame and loads any backing file slice before page mapping.
    ///
    /// Initializing through the kernel-mapped physical frame avoids write faults under
    /// `CR0.WP` when user protection bits omit `PROT_WRITE` (`PROT_READ` or `PROT_NONE`).
    ///
    /// # Safety
    ///
    /// `frame_ptr` must be non-null and uniquely writable for `pmm::PAGE_SIZE` contiguous bytes
    /// for the duration of the call. `FILE_READ_HOOK` must not be concurrently mutated.
    pub unsafe fn init_populated_frame(
        frame_ptr: *mut u8,
        file_path: Option<&str>,
        cur_offset: u64,
        file_size: u64,
    ) {
        core::ptr::write_bytes(frame_ptr, 0, pmm::PAGE_SIZE as usize);

        if let (Some(path), Some(read_fn)) = (file_path, FILE_READ_HOOK) {
            if cur_offset < file_size {
                let to_read = core::cmp::min(pmm::PAGE_SIZE, file_size - cur_offset) as usize;
                let slice = core::slice::from_raw_parts_mut(frame_ptr, to_read);
                let _ = read_fn(path, cur_offset, slice);
            }
        }
    }

    /// Initializes a physical frame and maps it at `vaddr` in the active address space.
    ///
    /// # Safety
    ///
    /// `frame` must be a valid, uniquely owned, identity-mapped physical frame writable for
    /// `pmm::PAGE_SIZE` bytes. `active_pml4()` and its page tables must satisfy `map_page`
    /// preconditions, with no concurrent edits to `FILE_READ_HOOK` or the active page tables.
    #[cfg(not(test))]
    unsafe fn populate_and_map_page(
        vaddr: u64,
        frame: u64,
        page_flags: u64,
        file_path: Option<&str>,
        cur_offset: u64,
        file_size: u64,
    ) -> Result<(), &'static str> {
        init_populated_frame(frame as *mut u8, file_path, cur_offset, file_size);
        map_page(vaddr, frame, page_flags)?;
        keira_arch::cpu::invlpg(vaddr as usize);
        Ok(())
    }

    /// Simulates frame initialization against a stack scratch buffer during host unit tests.
    ///
    /// # Safety
    ///
    /// Callers must ensure `FILE_READ_HOOK` is not concurrently mutated while
    /// `init_populated_frame` reads it.
    #[cfg(test)]
    unsafe fn populate_and_map_page(
        _vaddr: u64,
        _frame: u64,
        _page_flags: u64,
        file_path: Option<&str>,
        cur_offset: u64,
        file_size: u64,
    ) -> Result<(), &'static str> {
        let mut scratch = [0u8; 4096];
        init_populated_frame(scratch.as_mut_ptr(), file_path, cur_offset, file_size);
        Ok(())
    }

    /// Unmaps and frees `allocated_bytes` of populated pages starting at `start_vaddr`.
    ///
    /// # Safety
    ///
    /// `start_vaddr` must be page-aligned and `[start_vaddr, start_vaddr + allocated_bytes)`
    /// must hold pages valid for `free_and_unmap_page` in the active address space without
    /// active aliases or concurrent page-table mutations.
    unsafe fn rollback_populated_pages(
        start_vaddr: u64,
        allocated_bytes: u64,
        base_err: &'static str,
        rollback_err: &'static str,
    ) -> &'static str {
        let mut rollback_offset = 0u64;
        let mut first_rollback_err = None;
        while rollback_offset < allocated_bytes {
            if let Err(e) = free_and_unmap_page(start_vaddr + rollback_offset) {
                if first_rollback_err.is_none() {
                    first_rollback_err = Some(e);
                }
            }
            rollback_offset += pmm::PAGE_SIZE;
        }
        if first_rollback_err.is_some() {
            rollback_err
        } else {
            base_err
        }
    }

    /// Creates an anonymous or file-backed virtual memory mapping in the active address space.
    ///
    /// # Safety
    ///
    /// Callers must hold exclusive access to `VMA_TABLE` and ensure `MMAP_ASLR_OFFSET_HOOK` and
    /// `FILE_READ_HOOK` are not concurrently mutated. `active_pml4()` and its traversed tables
    /// must be valid, identity-mapped and writable. Frames allocated under `MAP_POPULATE` must
    /// be writable via identity mapping with no concurrent page-table mutations.
    pub unsafe fn sys_mmap_file(
        hint_addr: u64,
        length: u64,
        prot: u32,
        flags: u32,
        file_path: Option<&str>,
        file_offset: u64,
        file_size: u64,
    ) -> Result<u64, &'static str> {
        if length == 0 {
            return Err("Invalid mmap length (0)");
        }

        // Validate protection bits
        if (prot & !SUPPORTED_PROT) != 0 {
            return Err("Invalid protection flags (EINVAL)");
        }

        // Strict W^X policy enforcement
        if (prot & PROT_WRITE) != 0 && (prot & PROT_EXEC) != 0 {
            return Err("W^X violation: simultaneous PROT_WRITE and PROT_EXEC prohibited");
        }

        let aligned_len = match length.checked_add(pmm::PAGE_SIZE - 1) {
            Some(l) => l & !(pmm::PAGE_SIZE - 1),
            None => return Err("Integer overflow calculating mmap length"),
        };

        if aligned_len == 0 || aligned_len > (MMAP_END - MMAP_START) {
            return Err("Invalid aligned mmap length");
        }

        let cur_pml4 = active_pml4();

        let start_vaddr = if (flags & MAP_FIXED) != 0 {
            if !(MMAP_START..MMAP_END).contains(&hint_addr) {
                return Err("MAP_FIXED address outside user mmap region");
            }
            if !hint_addr.is_multiple_of(pmm::PAGE_SIZE) {
                return Err("MAP_FIXED address is not page-aligned");
            }
            let fixed_end = match hint_addr.checked_add(aligned_len) {
                Some(e) => e,
                None => return Err("Integer overflow in MAP_FIXED range"),
            };
            if fixed_end > MMAP_END {
                return Err("MAP_FIXED range exceeds user mmap boundary");
            }

            // 1. Check for collision with existing active VMAs in the same address space
            {
                let _guard = VMA_LOCK.lock();
                for vma in VMA_TABLE.iter() {
                    if vma.is_active
                        && vma.pml4_phys == cur_pml4
                        && !(fixed_end <= vma.start || hint_addr >= vma.end)
                    {
                        return Err("MAP_FIXED collision with existing VMA mapping");
                    }
                }
            }

            // 2. Check for collision with present page table mappings (e.g. ELF segments, heap, stack)
            let mut check_offset = 0u64;
            while check_offset < aligned_len {
                let check_vaddr = hint_addr + check_offset;
                if is_page_mapped_in_pml4(cur_pml4, check_vaddr) {
                    return Err("MAP_FIXED collision with present page table mapping");
                }
                check_offset += pmm::PAGE_SIZE;
            }

            hint_addr
        } else {
            match find_free_mmap_range(cur_pml4, aligned_len) {
                Some(vaddr) => vaddr,
                None => return Err("Out of virtual address space in mmap region"),
            }
        };

        // Find and reserve free VMA slot before touching physical memory or page tables
        let slot_idx = {
            let _guard = VMA_LOCK.lock();
            let mut vma_slot = None;
            for (i, vma) in VMA_TABLE.iter().enumerate() {
                if !vma.is_active {
                    vma_slot = Some(i);
                    break;
                }
            }
            let slot_idx = vma_slot.ok_or("Max process VMA mapping table capacity reached")?;
            VMA_TABLE[slot_idx].is_active = true;
            VMA_TABLE[slot_idx].pml4_phys = cur_pml4;
            VMA_TABLE[slot_idx].start = start_vaddr;
            VMA_TABLE[slot_idx].end = start_vaddr + aligned_len;
            slot_idx
        };

        let mut page_flags = PAGE_PRESENT;
        if (prot & (PROT_READ | PROT_WRITE | PROT_EXEC)) != 0 {
            page_flags |= PAGE_USER;
        }
        if (prot & PROT_WRITE) != 0 {
            page_flags |= PAGE_WRITABLE;
        }
        #[cfg(target_arch = "x86_64")]
        if (prot & PROT_EXEC) == 0 {
            page_flags |= PAGE_NO_EXECUTE;
        }

        // Under demand paging, anonymous mappings do not allocate physical frames upfront
        // unless MAP_POPULATE is explicitly requested. Unmapped pages fault in on-demand via #PF.
        if (flags & MAP_POPULATE) != 0 {
            let mut allocated_pages = 0u64;
            while allocated_pages < aligned_len {
                let vaddr = start_vaddr + allocated_pages;
                let frame = match pmm::alloc_frame() {
                    Some(f) => f,
                    None => {
                        {
                            let _guard = VMA_LOCK.lock();
                            VMA_TABLE[slot_idx].is_active = false;
                        }
                        return Err(rollback_populated_pages(
                            start_vaddr,
                            allocated_pages,
                            "Out of physical memory during mmap allocation",
                            "Out of physical memory during mmap allocation (rollback cleanup error encountered)",
                        ));
                    }
                };

                if let Err(e) = populate_and_map_page(
                    vaddr,
                    frame,
                    page_flags,
                    file_path,
                    file_offset + allocated_pages,
                    file_size,
                ) {
                    pmm::free_frame(frame);
                    {
                        let _guard = VMA_LOCK.lock();
                        VMA_TABLE[slot_idx].is_active = false;
                    }
                    return Err(rollback_populated_pages(
                        start_vaddr,
                        allocated_pages,
                        e,
                        "Failed to map page during mmap allocation (rollback cleanup error encountered)",
                    ));
                }

                allocated_pages += pmm::PAGE_SIZE;
            }
        }

        // Record authoritative VMA tagged with active PML4 ownership
        let mut vma = Vma {
            pml4_phys: cur_pml4,
            start: start_vaddr,
            end: start_vaddr + aligned_len,
            prot,
            flags,
            is_active: true,
            file_backed: false,
            file_path: [0u8; 128],
            file_path_len: 0,
            file_offset,
            file_size,
        };
        if let Some(path) = file_path {
            vma.file_backed = true;
            let p_bytes = path.as_bytes();
            let copy_len = core::cmp::min(p_bytes.len(), 128);
            vma.file_path[..copy_len].copy_from_slice(&p_bytes[..copy_len]);
            vma.file_path_len = copy_len;
        }
        {
            let _guard = VMA_LOCK.lock();
            VMA_TABLE[slot_idx] = vma;
        }

        Ok(start_vaddr)
    }

    /// Creates an anonymous virtual memory mapping in the active address space.
    ///
    /// # Safety
    ///
    /// Callers must uphold the preconditions of `sys_mmap_file`: exclusive access to
    /// `VMA_TABLE`, no concurrent mutation of `MMAP_ASLR_OFFSET_HOOK` or `FILE_READ_HOOK` and
    /// valid, identity-mapped active page tables synchronized against concurrent edits.
    pub unsafe fn sys_mmap(
        hint_addr: u64,
        length: u64,
        prot: u32,
        flags: u32,
    ) -> Result<u64, &'static str> {
        sys_mmap_file(hint_addr, length, prot, flags, None, 0, 0)
    }

    /// Unmaps a virtual memory range from the active address space and returns bytes unmapped.
    ///
    /// # Safety
    ///
    /// Callers must hold exclusive access to `VMA_TABLE` and synchronize concurrent edits to
    /// `active_pml4()` page tables. `active_pml4()` and its page tables must be valid,
    /// identity-mapped and writable. No active Rust references may access `[addr, addr +
    /// aligned_len)` during or after unmapping.
    pub unsafe fn sys_munmap_ext(addr: u64, length: u64) -> Result<u64, (&'static str, u64)> {
        if length == 0 || !addr.is_multiple_of(pmm::PAGE_SIZE) {
            return Err(("Invalid address alignment or zero length for munmap", 0));
        }

        if !(MMAP_START..MMAP_END).contains(&addr) {
            return Err(("Address outside user mmap region", 0));
        }

        let aligned_len = match length.checked_add(pmm::PAGE_SIZE - 1) {
            Some(l) => l & !(pmm::PAGE_SIZE - 1),
            None => return Err(("Integer overflow in munmap length", 0)),
        };

        if aligned_len == 0 {
            return Err(("Invalid aligned munmap length", 0));
        }

        let target_end = match addr.checked_add(aligned_len) {
            Some(e) => e,
            None => return Err(("Integer overflow in target unmap range", 0)),
        };

        let cur_pml4 = active_pml4();

        // Verify range resides inside an active VMA belonging to current address space
        let mut matching_vma = None;
        for (i, vma) in VMA_TABLE.iter().enumerate() {
            if vma.is_active
                && vma.pml4_phys == cur_pml4
                && addr >= vma.start
                && target_end <= vma.end
            {
                matching_vma = Some(i);
                break;
            }
        }

        let vma_idx = match matching_vma {
            Some(i) => i,
            None => return Err(("No matching active user VMA for munmap range", 0)),
        };
        let (orig_vma, split_slot) = {
            let _guard = VMA_LOCK.lock();
            let orig_vma = VMA_TABLE[vma_idx];
            // Reserve a split slot whenever a middle split or partial back-trim could occur
            let needs_split_slot = addr > orig_vma.start;
            let split_slot = if needs_split_slot {
                let mut free_slot = None;
                for (i, vma) in VMA_TABLE.iter().enumerate() {
                    if !vma.is_active {
                        free_slot = Some(i);
                        break;
                    }
                }
                match free_slot {
                    Some(s) => Some(s),
                    None => {
                        return Err(("Max VMA capacity reached during partial munmap split", 0))
                    }
                }
            } else {
                None
            };
            (orig_vma, split_slot)
        };

        // Unmap physical pages with strict error tracking and partial VMA synchronization.
        // For lazily mapped pages, only unmap pages that were actually faulted into the page table.
        let mut offset = 0u64;
        let mut unmap_err = None;
        while offset < aligned_len {
            let vaddr = addr + offset;
            #[cfg(not(test))]
            let is_mapped = is_page_mapped_in_pml4(cur_pml4, vaddr);
            #[cfg(test)]
            let is_mapped = true;

            if is_mapped {
                if let Err(e) = free_and_unmap_page(vaddr) {
                    unmap_err = Some(e);
                    break;
                }
            }
            offset += pmm::PAGE_SIZE;
        }

        let actual_unmapped_len = offset;
        let actual_target_end = addr + actual_unmapped_len;

        // Update VMA metadata to reflect only the pages that were successfully unmapped
        if actual_unmapped_len > 0 {
            let _guard = VMA_LOCK.lock();
            if addr == orig_vma.start && actual_target_end == orig_vma.end {
                // Case 1: Exact match -> deactivate
                VMA_TABLE[vma_idx].is_active = false;
            } else if addr == orig_vma.start && actual_target_end < orig_vma.end {
                // Case 2: Front trim -> shrink start
                let unmapped_delta = actual_target_end - orig_vma.start;
                VMA_TABLE[vma_idx].start = actual_target_end;
                if VMA_TABLE[vma_idx].file_backed {
                    VMA_TABLE[vma_idx].file_offset = VMA_TABLE[vma_idx]
                        .file_offset
                        .saturating_add(unmapped_delta);
                }
            } else if addr > orig_vma.start && actual_target_end == orig_vma.end {
                // Case 3: Back trim -> shrink end
                VMA_TABLE[vma_idx].end = addr;
            } else if let Some(new_idx) = split_slot {
                // Case 4: Middle split -> left half stays in vma_idx, right half in new_idx
                let orig = VMA_TABLE[vma_idx];
                VMA_TABLE[vma_idx].end = addr;
                let mut right_vma = orig;
                right_vma.start = actual_target_end;
                right_vma.end = orig_vma.end;
                if right_vma.file_backed {
                    let right_delta = actual_target_end - orig_vma.start;
                    right_vma.file_offset = orig_vma.file_offset.saturating_add(right_delta);
                }
                VMA_TABLE[new_idx] = right_vma;
            }
        }

        if let Some(e) = unmap_err {
            return Err((e, actual_unmapped_len));
        }

        Ok(actual_unmapped_len)
    }

    /// Unmaps a virtual memory range from the active address space.
    ///
    /// # Safety
    ///
    /// Callers must uphold the preconditions of `sys_munmap_ext`: exclusive access to
    /// `VMA_TABLE`, synchronized valid identity-mapped `active_pml4()` page tables and no active
    /// references to the unmapped range.
    pub unsafe fn sys_munmap(addr: u64, length: u64) -> Result<(), &'static str> {
        match sys_munmap_ext(addr, length) {
            Ok(_) => Ok(()),
            Err((err, _)) => Err(err),
        }
    }

    /// Updates protection flags on a VMA range in the active address space.
    ///
    /// # Safety
    ///
    /// Callers must hold exclusive access to `VMA_TABLE` and synchronize concurrent edits to
    /// `active_pml4()` page tables. `active_pml4()` and its page tables must be valid,
    /// identity-mapped and writable. `prot` must remain compatible with any active memory
    /// references inside `[addr, addr + aligned_len)`.
    pub unsafe fn sys_mprotect(addr: u64, length: u64, prot: u32) -> Result<(), &'static str> {
        if length == 0 || !addr.is_multiple_of(pmm::PAGE_SIZE) {
            return Err("Invalid address alignment or zero length for mprotect");
        }

        if (prot & !SUPPORTED_PROT) != 0 {
            return Err("Invalid protection flags (EINVAL)");
        }

        // Strict W^X policy enforcement
        if (prot & PROT_WRITE) != 0 && (prot & PROT_EXEC) != 0 {
            return Err("W^X violation: simultaneous PROT_WRITE and PROT_EXEC prohibited");
        }

        if !(MMAP_START..MMAP_END).contains(&addr) {
            return Err("Address outside user mmap region");
        }

        let aligned_len = match length.checked_add(pmm::PAGE_SIZE - 1) {
            Some(l) => l & !(pmm::PAGE_SIZE - 1),
            None => return Err("Integer overflow in mprotect length"),
        };

        if aligned_len == 0 {
            return Err("Invalid aligned mprotect length");
        }

        let target_end = match addr.checked_add(aligned_len) {
            Some(e) => e,
            None => return Err("Integer overflow in target mprotect range"),
        };

        let cur_pml4 = active_pml4();

        // Verify range resides inside an active VMA belonging to current address space
        let mut matching_vma = None;
        for (i, vma) in VMA_TABLE.iter().enumerate() {
            if vma.is_active
                && vma.pml4_phys == cur_pml4
                && addr >= vma.start
                && target_end <= vma.end
            {
                matching_vma = Some(i);
                break;
            }
        }

        let vma_idx = matching_vma.ok_or("No matching active user VMA for mprotect range")?;
        let orig_vma = VMA_TABLE[vma_idx];

        // If protection is identical, no metadata update or splitting needed
        if orig_vma.prot == prot {
            return Ok(());
        }

        // Check required free slots before modifying page protections
        let is_exact = addr == orig_vma.start && target_end == orig_vma.end;
        let is_middle = addr > orig_vma.start && target_end < orig_vma.end;

        let required_slots = if is_exact {
            0
        } else if is_middle {
            2
        } else {
            1
        };

        let mut found_slots = [0usize; 2];
        let mut found_count = 0;
        if required_slots > 0 {
            for (i, vma) in VMA_TABLE.iter().enumerate() {
                if !vma.is_active {
                    found_slots[found_count] = i;
                    found_count += 1;
                    if found_count == required_slots {
                        break;
                    }
                }
            }
            if found_count < required_slots {
                return Err("Max VMA capacity reached during partial mprotect split");
            }
        }

        let mut page_flags = 0u64;
        if (prot & (PROT_READ | PROT_WRITE | PROT_EXEC)) != 0 {
            page_flags |= PAGE_USER;
        }
        if (prot & PROT_WRITE) != 0 {
            page_flags |= PAGE_WRITABLE;
        }
        #[cfg(target_arch = "x86_64")]
        if (prot & PROT_EXEC) == 0 {
            page_flags |= PAGE_NO_EXECUTE;
        }

        let orig_page_flags = {
            let mut f = 0u64;
            if (orig_vma.prot & (PROT_READ | PROT_WRITE | PROT_EXEC)) != 0 {
                f |= PAGE_USER;
            }
            if (orig_vma.prot & PROT_WRITE) != 0 {
                f |= PAGE_WRITABLE;
            }
            #[cfg(target_arch = "x86_64")]
            if (orig_vma.prot & PROT_EXEC) == 0 {
                f |= PAGE_NO_EXECUTE;
            }
            f
        };

        // Apply new protection flags across virtual pages with rollback on intermediate failure
        let mut offset = 0u64;
        while offset < aligned_len {
            let vaddr = addr + offset;
            match mprotect_page(vaddr, page_flags) {
                Ok(()) => {}
                Err("Page not mapped")
                | Err("Page not mapped (PDPT missing)")
                | Err("Page not mapped (PD missing)")
                | Err("Page not mapped (PT missing)") => {}
                Err(e) => {
                    let mut rollback_offset = 0u64;
                    while rollback_offset < offset {
                        let _ = mprotect_page(addr + rollback_offset, orig_page_flags);
                        rollback_offset += pmm::PAGE_SIZE;
                    }
                    return Err(e);
                }
            }
            offset += pmm::PAGE_SIZE;
        }

        // Split VMA metadata
        if is_exact {
            VMA_TABLE[vma_idx].prot = prot;
        } else if addr == orig_vma.start && target_end < orig_vma.end {
            // Front split: [addr, target_end) with new prot, [target_end, orig_vma.end) with old prot
            let new_slot = found_slots[0];
            let mut front_vma = orig_vma;
            front_vma.start = addr;
            front_vma.end = target_end;
            front_vma.prot = prot;

            let mut back_vma = orig_vma;
            back_vma.start = target_end;
            if back_vma.file_backed {
                let delta = target_end - orig_vma.start;
                back_vma.file_offset = orig_vma.file_offset.saturating_add(delta);
            }

            VMA_TABLE[vma_idx] = back_vma;
            VMA_TABLE[new_slot] = front_vma;
        } else if addr > orig_vma.start && target_end == orig_vma.end {
            // Back split: [orig_vma.start, addr) with old prot, [addr, target_end) with new prot
            let new_slot = found_slots[0];
            let mut back_vma = orig_vma;
            back_vma.start = addr;
            back_vma.end = target_end;
            back_vma.prot = prot;
            if back_vma.file_backed {
                let delta = addr - orig_vma.start;
                back_vma.file_offset = orig_vma.file_offset.saturating_add(delta);
            }

            VMA_TABLE[vma_idx].end = addr;
            VMA_TABLE[new_slot] = back_vma;
        } else if is_middle {
            // Middle split: [orig_vma.start, addr) old, [addr, target_end) new, [target_end, orig_vma.end) old
            let slot1 = found_slots[0];
            let slot2 = found_slots[1];

            let mut mid_vma = orig_vma;
            mid_vma.start = addr;
            mid_vma.end = target_end;
            mid_vma.prot = prot;
            if mid_vma.file_backed {
                let mid_delta = addr - orig_vma.start;
                mid_vma.file_offset = orig_vma.file_offset.saturating_add(mid_delta);
            }

            let mut right_vma = orig_vma;
            right_vma.start = target_end;
            right_vma.end = orig_vma.end;
            if right_vma.file_backed {
                let right_delta = target_end - orig_vma.start;
                right_vma.file_offset = orig_vma.file_offset.saturating_add(right_delta);
            }

            VMA_TABLE[vma_idx].end = addr;
            VMA_TABLE[slot1] = mid_vma;
            VMA_TABLE[slot2] = right_vma;
        }

        Ok(())
    }

    /// Flushes dirty pages of a shared file-backed VMA through the registered sync hook.
    ///
    /// # Safety
    ///
    /// Callers must ensure `VMA_TABLE` and `FILE_SYNC_HOOK` are not concurrently mutated and
    /// synchronize access to `active_pml4()` page tables. Under `#[cfg(not(test))]`,
    /// `active_pml4()` and traversed page tables must be valid, identity-mapped and writable,
    /// and every present mapped page in `[addr, addr + aligned_len)` must be safely readable at
    /// its virtual address for up to `PAGE_SIZE` bytes without data races.
    pub unsafe fn sys_msync(addr: u64, length: u64, _flags: u32) -> Result<(), &'static str> {
        if length == 0 {
            return Err("Invalid msync length (0)");
        }
        if !addr.is_multiple_of(pmm::PAGE_SIZE) {
            return Err("Address is not page-aligned (EINVAL)");
        }

        let aligned_len = match length.checked_add(pmm::PAGE_SIZE - 1) {
            Some(l) => l & !(pmm::PAGE_SIZE - 1),
            None => return Err("Integer overflow calculating msync length"),
        };

        let target_end = match addr.checked_add(aligned_len) {
            Some(e) => e,
            None => return Err("Integer overflow in msync address range"),
        };

        let cur_pml4 = active_pml4();
        let vma = match find_active_vma(cur_pml4, addr) {
            Some(v) => v,
            None => return Err("No active VMA found enclosing address (ENOMEM)"),
        };

        if target_end > vma.end {
            return Err("msync range exceeds VMA boundary (ENOMEM)");
        }

        // If anonymous or not shared, msync succeeds without writing to disk
        if !vma.file_backed || (vma.flags & MAP_SHARED) == 0 {
            return Ok(());
        }

        let path = match vma.file_path_str() {
            Some(p) => p,
            None => return Err("Invalid file path in file-backed VMA"),
        };

        let sync_fn = match FILE_SYNC_HOOK {
            Some(f) => f,
            None => return Err("No file sync hook registered"),
        };

        let mut curr_vaddr = addr;
        while curr_vaddr < target_end {
            #[cfg(not(test))]
            {
                if let Some(pte_ptr) = get_pte_mut_in_pml4(cur_pml4, curr_vaddr) {
                    let pte = *pte_ptr;
                    if (pte & PAGE_PRESENT) != 0 {
                        let is_dirty = (pte & PAGE_DIRTY) != 0 || (vma.prot & PROT_WRITE) != 0;
                        if is_dirty {
                            let page_delta = curr_vaddr - vma.start;
                            let current_file_offset = vma.file_offset + page_delta;

                            if current_file_offset < vma.file_size {
                                let write_len = core::cmp::min(
                                    pmm::PAGE_SIZE,
                                    vma.file_size - current_file_offset,
                                ) as usize;

                                let src_slice =
                                    core::slice::from_raw_parts(curr_vaddr as *const u8, write_len);
                                sync_fn(path, current_file_offset, src_slice)?;
                            }

                            *pte_ptr = pte & !PAGE_DIRTY;
                            keira_arch::cpu::invlpg(curr_vaddr as usize);
                        }
                    }
                }
            }
            #[cfg(test)]
            {
                let page_delta = curr_vaddr - vma.start;
                let current_file_offset = vma.file_offset + page_delta;
                if current_file_offset < vma.file_size {
                    let write_len =
                        core::cmp::min(pmm::PAGE_SIZE, vma.file_size - current_file_offset)
                            as usize;
                    let dummy = [0u8; 4096];
                    sync_fn(path, current_file_offset, &dummy[..write_len])?;
                }
            }
            curr_vaddr += pmm::PAGE_SIZE;
        }

        Ok(())
    }

    /// Creates an anonymous virtual memory mapping in the active address space.
    ///
    /// # Safety
    ///
    /// Callers must uphold the preconditions of `sys_mmap` (`sys_mmap_file`): exclusive access
    /// to `VMA_TABLE`, no concurrent mutation of `MMAP_ASLR_OFFSET_HOOK` or `FILE_READ_HOOK` and
    /// valid, identity-mapped active page tables synchronized against concurrent edits.
    pub unsafe fn mmap_anonymous(
        hint_addr: u64,
        length: u64,
        prot: u32,
        flags: u32,
    ) -> Result<u64, &'static str> {
        sys_mmap(hint_addr, length, prot, flags | MAP_ANONYMOUS)
    }

    /// Unmaps a virtual memory range from the active address space.
    ///
    /// # Safety
    ///
    /// Callers must uphold the preconditions of `sys_munmap` (`sys_munmap_ext`): exclusive
    /// access to `VMA_TABLE`, synchronized valid identity-mapped `active_pml4()` page tables and
    /// no active references to the unmapped range.
    pub unsafe fn munmap_pages(addr: u64, length: u64) -> Result<(), &'static str> {
        sys_munmap(addr, length)
    }

    /// Updates protection flags on a VMA range in the active address space.
    ///
    /// # Safety
    ///
    /// Callers must uphold the preconditions of `sys_mprotect`: exclusive access to `VMA_TABLE`,
    /// synchronized valid identity-mapped `active_pml4()` page tables and protection flags
    /// compatible with any active memory references inside the range.
    pub unsafe fn mprotect_pages(addr: u64, length: u64, prot: u32) -> Result<(), &'static str> {
        sys_mprotect(addr, length, prot)
    }

    /// Validates that a user virtual address range lies within user-space bounds.
    ///
    /// # Safety
    ///
    /// Currently delegates solely to `validate_virt_addr_range` without dereferencing memory or
    /// accessing globals, though callers should pass a valid user range when advising mappings.
    pub const MADV_PAGEOUT: u32 = 21;

    /// Applies a memory advice operation, including ``MADV_PAGEOUT`` anonymous page swapping.
    ///
    /// # Safety
    ///
    /// `addr` and `length` must reference a valid user VMA range with serialized access to
    /// `VMA_TABLE`, page tables and swap state.
    pub unsafe fn madvise_pages(addr: u64, length: u64, advice: u32) -> Result<(), &'static str> {
        validate_virt_addr_range(addr, length)?;
        if advice != MADV_PAGEOUT || length == 0 {
            return Ok(());
        }
        if !crate::swap::is_active() || !crate::swap::has_backend() {
            return Err("Swap space is not active");
        }
        let aligned_len = length.div_ceil(pmm::PAGE_SIZE) * pmm::PAGE_SIZE;
        let first_page = addr & !(pmm::PAGE_SIZE - 1);
        let end = first_page.saturating_add(aligned_len);
        let cur_pml4 = active_pml4();
        let vma =
            find_active_vma(cur_pml4, first_page).ok_or("No active VMA enclosing madvise range")?;
        if end > vma.end {
            return Err("madvise range exceeds VMA boundary");
        }
        if vma.file_backed {
            return Ok(());
        }
        let mut curr = first_page;
        while curr < end {
            #[cfg(all(not(test), target_arch = "x86_64"))]
            {
                let _ = crate::vmm::fault::swap_out_page(curr);
            }
            curr += pmm::PAGE_SIZE;
        }
        Ok(())
    }
}

pub use self::descriptor::*;
pub use self::hooks::*;
pub use self::invariants::*;
pub use self::ops::*;
pub use self::table::*;
