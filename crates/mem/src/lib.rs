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

//! Memory Management Subsystem for Keira Kernel.
//!
//! Encompasses physical frame allocation (PMM), 4-level paging and virtual memory areas (VMM),
//! segregated kernel heap (Heap), slab-like descriptor object caches (Slab), contiguous
//! bus master buffers (DMA) and anonymous page slot swapping (Swap).

#![cfg_attr(not(test), no_std)]
#![allow(static_mut_refs)]

#[cfg(test)]
extern crate std;

pub mod dma;
pub mod heap;
pub mod pmm;
pub mod slab;
pub mod swap;
pub mod vmm;

pub use dma::{alloc_dma_buffer, DmaBuffer, ScatterGatherEntry};
pub use heap::{
    heap_get_active_alloc_count, heap_get_alloc_count, heap_get_arena_used, heap_get_free,
    heap_get_peak, heap_get_telemetry, heap_get_total, heap_get_used, heap_init, heap_stress_test,
    kfree, kmalloc, BlockHeader, BLOCK_MAGIC, LARGE_CLASS, NUM_SIZE_CLASSES, SIZE_CLASSES,
};
#[cfg(test)]
pub use pmm::TEST_MUTEX;
pub use pmm::{
    active_shared_frames, alloc_contiguous_frames, alloc_frame, alloc_order, frame_refcount,
    free_contiguous_frames, free_frame, free_memory, get_all_zones, get_cow_refcount_stats,
    get_freed_frame_count, get_stats, get_zone, init as pmm_init, is_any_zone_critical,
    is_any_zone_under_pressure, is_frame_allocated, is_valid_ram_range, mark_frame_allocated,
    mark_frame_free, max_physical_address, peak_shared_frames, pfn_to_zone, release_frame,
    reset_pmm_stats, reset_refcounts, retain_frame, set_test_ram_region, set_test_ram_region_empty,
    total_memory, total_usable_memory, used_memory, verify_pmm_invariants,
    verify_pmm_invariants_locked, FreeArea, MemoryZone, ZoneType, KERNEL_BASE_1MB, MAX_ORDER,
    MAX_PHYS_ADDR_LIMIT, MAX_SHARED_COW_FRAMES, MAX_TRACKED_FRAMES, ORDER_COUNT, PAGE_SIZE,
    PAGE_SIZE_4K,
};
pub use slab::{
    get_all_kmem_caches, kmem_cache_alloc, kmem_cache_create, kmem_cache_free, CpuDepot,
    GlobalDepot, KmemCache, Magazine, ALL_KMEM_CACHES, DENTRY_CACHE, DEPOT_CAPACITY, FD_CACHE,
    INODE_CACHE, MAGAZINE_CAPACITY, MAX_CPU_CORES, TASK_CACHE, VMA_CACHE,
};
pub use swap::{
    alloc_swap_slot, clear_swap_backend, free_swap_slot, has_backend, is_active as swap_is_active,
    read_swap_page, register_swap_backend, swap_stats, swapoff, swapon, sys_swapoff, sys_swapon,
    write_swap_page, SwapReadHook, SwapStats, SwapWriteHook,
};
pub use vmm::{
    active_pml4, boot_pml4, cleanup_vmas_for_pml4, clone_kernel_pml4, clone_user_address_space,
    clone_user_address_space_cow, clone_vmas_for_pml4, find_free_mmap_range, for_each_vma_for_pml4,
    free_and_unmap_page, free_user_pages, get_file_read_hook, get_file_sync_hook, get_kaslr_offset,
    get_phys_addr, get_phys_addr_in_pml4, get_pte_in_pml4, get_vmas_for_pml4, init_boot_pml4,
    is_page_mapped_in_pml4, madvise_pages, map_huge_2m_page, map_page, mmap_anonymous,
    mprotect_pages, munmap_pages, register_file_backing_hooks, register_mmap_aslr_hook,
    swap_out_page, switch_address_space, sys_mmap, sys_mmap_file, sys_mprotect, sys_msync,
    sys_munmap, sys_munmap_ext, total_active_vmas, translate_pte_to_phys, unmap_huge_2m_page,
    unmap_page, validate_virt_addr_range, verify_vma_pte_invariants, vmm_get_cow_stats,
    vmm_get_fault_stats, vmm_get_swap_stats, FileReadHook, FileSyncHook, Vma, GB_1_IDENTITY_MAP,
    MAP_SHARED, MAX_VMAS, MS_ASYNC, MS_INVALIDATE, MS_SYNC, PAGE_ACCESSED, PAGE_COW, PAGE_DIRTY,
    PAGE_HUGE, PAGE_NO_CACHE, PAGE_NO_EXECUTE, PAGE_PRESENT, PAGE_USER, PAGE_WRITABLE,
    PAGE_WRITE_THROUGH, PROT_EXEC, PROT_NONE, PROT_READ, PROT_WRITE, PTE_ADDR_MASK,
    PTE_ADDR_MASK_1G, PTE_ADDR_MASK_2M, PTE_ADDR_MASK_4K, USER_MAX_VADDR, USER_MIN_VADDR,
};

/// Initializes early physical and virtual memory subsystems from Multiboot2 descriptors.
///
/// # Safety
///
/// The caller must ensure `multiboot_info_ptr` references valid bootloader structures
/// and `initrd_end` / `heap_end` specify accurate kernel boundary markers.
pub unsafe fn init(multiboot_info_ptr: u64, initrd_end: u64, heap_end: u64) {
    let kernel_end = if initrd_end > heap_end {
        initrd_end
    } else {
        heap_end
    };

    pmm::init(multiboot_info_ptr, kernel_end);
    vmm::init_boot_pml4();
}

#[cfg(test)]
mod tests;
