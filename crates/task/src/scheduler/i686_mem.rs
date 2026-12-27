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

//! Flat-memory process image slots for i686 `fork()` and thread scheduling.
//!
//! The i686 profile runs in flat 32-bit Protected Mode with hardware paging
//! disabled (`CR0.PG = 0`). All tasks share one linear address space, so
//! process isolation is provided by saving the user image into per-slot
//! snapshot buffers when leaving a process and restoring it when returning.
//! Snapshot buffers live in kernel BSS below the fixed user base so they
//! never overlap live user mappings or PMM-managed kernel allocations.

#[cfg(target_arch = "x86")]
pub mod snapshots {
    use crate::scheduler::core::{
        CURRENT_TASK_IDX, MAX_TASKS, SCHEDULER_LOCK, TASKS, TASK_STACK_PAGES, TASK_STACK_SIZE,
    };
    use crate::scheduler::lifecycle::reap_orphaned_zombies_locked;
    use crate::scheduler::process::{
        user_task_count, CLONE_CHILD_CLEARTID, CLONE_CHILD_SETTID, CLONE_PARENT_SETTID,
        CLONE_SETTLS, CLONE_THREAD, CLONE_VM, ERR_RLIMIT_NPROC,
    };
    use crate::types::{InterruptContext, Task, TaskState};
    use keira_mem::pmm;
    use keira_mem::vmm::area::descriptor::{Vma, MAX_VMAS};
    use keira_mem::vmm::area::table::VMA_TABLE;

    /// Number of concurrent isolated flat-memory process image slots.
    pub const MAX_MEM_SLOTS: usize = 4;

    /// Fixed i686 user ELF load base shared with the userland linker script.
    pub const USER_CODE_BASE: u64 = 0x0100_0000;

    /// Fixed user stack window snapshotted for every process image.
    pub const USER_STACK_BASE: u64 = 0x07F8_0000;
    pub const USER_STACK_TOP: u64 = 0x07FF_F000;

    /// Maximum pages captured per process image slot (160 pages, kept in kernel BSS).
    pub const MAX_SNAP_PAGES: usize = 160;

    /// Stack window snapshotted near the top of the fixed user stack (64 pages).
    const USER_STACK_SNAP_BASE: u64 = USER_STACK_TOP - 64 * pmm::PAGE_SIZE;

    static mut SLOT_USED: [bool; MAX_MEM_SLOTS] = [false; MAX_MEM_SLOTS];
    static mut SLOT_PAGE_COUNT: [usize; MAX_MEM_SLOTS] = [0; MAX_MEM_SLOTS];
    static mut SLOT_VADDRS: [[u64; MAX_SNAP_PAGES]; MAX_MEM_SLOTS] =
        [[0u64; MAX_SNAP_PAGES]; MAX_MEM_SLOTS];
    /// Per-slot snapshot page storage in kernel BSS below the fixed i686 user base.
    static mut SLOT_PAGES: [[[u8; 4096]; MAX_SNAP_PAGES]; MAX_MEM_SLOTS] =
        [[[0u8; 4096]; MAX_SNAP_PAGES]; MAX_MEM_SLOTS];
    static mut SLOT_VMAS: [[Vma; MAX_VMAS]; MAX_MEM_SLOTS] =
        [[Vma::empty(); MAX_VMAS]; MAX_MEM_SLOTS];
    static mut SLOT_IMAGE_END: [u64; MAX_MEM_SLOTS] = [USER_CODE_BASE; MAX_MEM_SLOTS];
    static mut SLOT_BRK_START: [u64; MAX_MEM_SLOTS] = [0; MAX_MEM_SLOTS];
    static mut SLOT_BRK: [u64; MAX_MEM_SLOTS] = [0; MAX_MEM_SLOTS];
    static mut LOADED_SLOT: i32 = -1;

    /// Allocates a free flat-memory snapshot slot and zeroes its image metadata.
    ///
    /// # Safety
    /// Callers must serialize snapshot table access while holding the scheduler lock.
    pub unsafe fn alloc_slot() -> Option<u8> {
        for i in 0..MAX_MEM_SLOTS {
            if !SLOT_USED[i] {
                SLOT_USED[i] = true;
                SLOT_PAGE_COUNT[i] = 0;
                SLOT_IMAGE_END[i] = USER_CODE_BASE;
                SLOT_BRK_START[i] = 0;
                SLOT_BRK[i] = 0;
                SLOT_VMAS[i] = [Vma::empty(); MAX_VMAS];
                return Some(i as u8);
            }
        }
        None
    }

    /// Releases all snapshot frames owned by `slot`.
    ///
    /// # Safety
    /// `slot` must be allocated or zero and callers must serialize snapshot state.
    pub unsafe fn release_slot(slot: u8) {
        let idx = slot as usize;
        if idx >= MAX_MEM_SLOTS || !SLOT_USED[idx] {
            return;
        }
        for p in 0..SLOT_PAGE_COUNT[idx] {
            SLOT_VADDRS[idx][p] = 0;
        }
        SLOT_PAGE_COUNT[idx] = 0;
        SLOT_USED[idx] = false;
        if LOADED_SLOT == idx as i32 {
            LOADED_SLOT = -1;
        }
    }

    unsafe fn add_page(
        slot: usize,
        vaddr: u64,
        used_pages: &mut usize,
    ) -> Result<(), &'static str> {
        let page = vaddr & !(pmm::PAGE_SIZE - 1);
        for i in 0..*used_pages {
            if SLOT_VADDRS[slot][i] == page {
                return Ok(());
            }
        }
        if *used_pages >= MAX_SNAP_PAGES {
            return Err("Snapshot slot page limit exceeded");
        }
        SLOT_VADDRS[slot][*used_pages] = page;
        *used_pages += 1;
        Ok(())
    }

    unsafe fn add_range(
        slot: usize,
        start: u64,
        end: u64,
        used_pages: &mut usize,
    ) -> Result<(), &'static str> {
        if end <= start {
            return Ok(());
        }
        let mut page = start & !(pmm::PAGE_SIZE - 1);
        let end_page = (end.saturating_add(pmm::PAGE_SIZE - 1)) & !(pmm::PAGE_SIZE - 1);
        while page < end_page {
            add_page(slot, page, used_pages)?;
            page += pmm::PAGE_SIZE;
        }
        Ok(())
    }

    unsafe fn discard_pages(slot: usize, count: usize) {
        for p in 0..count {
            SLOT_VADDRS[slot][p] = 0;
        }
    }

    /// Captures the live flat user image and VMA table into `slot`.
    ///
    /// # Safety
    /// Must run in Ring 0 with valid flat user RAM and serialized snapshot/VMA state.
    pub unsafe fn capture_into_slot(
        slot: u8,
        image_end: u64,
        brk_start: u64,
        brk: u64,
    ) -> Result<(), &'static str> {
        let idx = slot as usize;
        if idx >= MAX_MEM_SLOTS || !SLOT_USED[idx] {
            return Err("Invalid snapshot slot");
        }

        let old_count = SLOT_PAGE_COUNT[idx];
        discard_pages(idx, old_count);
        SLOT_PAGE_COUNT[idx] = 0;

        let mut used_pages = 0usize;
        let result = (|| -> Result<(), &'static str> {
            add_range(idx, USER_CODE_BASE, image_end, &mut used_pages)?;
            if brk > brk_start {
                add_range(idx, brk_start, brk, &mut used_pages)?;
            }
            add_range(idx, USER_STACK_SNAP_BASE, USER_STACK_TOP, &mut used_pages)?;

            let table = &*core::ptr::addr_of!(VMA_TABLE);
            for vma in table.iter() {
                if vma.is_active {
                    add_range(idx, vma.start, vma.end, &mut used_pages)?;
                }
            }
            Ok(())
        })();

        if let Err(e) = result {
            discard_pages(idx, used_pages);
            return Err(e);
        }

        for p in 0..used_pages {
            let addr = SLOT_VADDRS[idx][p];
            let frame = SLOT_PAGES[idx][p].as_mut_ptr();
            core::ptr::copy_nonoverlapping(addr as *const u8, frame, 4096);
        }
        SLOT_PAGE_COUNT[idx] = used_pages;
        SLOT_IMAGE_END[idx] = image_end;
        SLOT_BRK_START[idx] = brk_start;
        SLOT_BRK[idx] = brk;
        SLOT_VMAS[idx] = *(&*core::ptr::addr_of!(VMA_TABLE));
        Ok(())
    }

    unsafe fn restore_from_slot(slot: u8) -> Result<(), &'static str> {
        let idx = slot as usize;
        if idx >= MAX_MEM_SLOTS || !SLOT_USED[idx] {
            return Err("Invalid snapshot slot");
        }
        for p in 0..SLOT_PAGE_COUNT[idx] {
            let addr = SLOT_VADDRS[idx][p];
            let frame = SLOT_PAGES[idx][p].as_ptr();
            core::ptr::copy_nonoverlapping(frame, addr as *mut u8, 4096);
        }
        *(&mut *core::ptr::addr_of_mut!(VMA_TABLE)) = SLOT_VMAS[idx];
        Ok(())
    }

    /// Marks the live image as a freshly launched user process in a new snapshot slot.
    ///
    /// # Safety
    /// Must run with scheduler access serialized after `load_elf` populated live memory.
    pub unsafe fn begin_user_process(
        task_idx: usize,
        image_end: u64,
        brk_start: u64,
        brk: u64,
    ) -> Result<u8, &'static str> {
        let slot = alloc_slot().ok_or("No free i686 process memory slots")?;
        *(&mut *core::ptr::addr_of_mut!(VMA_TABLE)) = [Vma::empty(); MAX_VMAS];
        SLOT_IMAGE_END[slot as usize] = image_end;
        SLOT_BRK_START[slot as usize] = brk_start;
        SLOT_BRK[slot as usize] = brk;
        LOADED_SLOT = slot as i32;
        if let Some(ref mut task) = TASKS[task_idx] {
            task.mem_slot = slot;
            task.mem_owner = true;
        }
        Ok(slot)
    }

    /// Releases the snapshot slot owned by `task_idx` (thread borrowers are untouched).
    ///
    /// # Safety
    /// Callers must serialize `TASKS` and snapshot state and must not be running on the
    /// released memory image.
    pub unsafe fn release_task_slot(task_idx: usize) {
        let (slot, owner) = match TASKS[task_idx] {
            Some(ref mut task) => (task.mem_slot, task.mem_owner),
            None => return,
        };
        if owner && (slot as usize) < MAX_MEM_SLOTS {
            release_slot(slot);
        }
        if let Some(ref mut task) = TASKS[task_idx] {
            task.mem_slot = 0;
            task.mem_owner = false;
        }
    }

    unsafe fn clone_slot_from_parent(child: u8, parent: u8) -> Result<(), &'static str> {
        let cidx = child as usize;
        let pidx = parent as usize;
        if cidx >= MAX_MEM_SLOTS || pidx >= MAX_MEM_SLOTS || !SLOT_USED[cidx] || !SLOT_USED[pidx] {
            return Err("Invalid clone snapshot slot");
        }
        let pcount = SLOT_PAGE_COUNT[pidx];
        let mut used = 0usize;
        for p in 0..pcount {
            if used >= MAX_SNAP_PAGES {
                discard_pages(cidx, used);
                return Err("Snapshot slot page limit exceeded");
            }
            let src = SLOT_PAGES[pidx][p].as_ptr();
            let dst = SLOT_PAGES[cidx][used].as_mut_ptr();
            core::ptr::copy_nonoverlapping(src, dst, 4096);
            SLOT_VADDRS[cidx][used] = SLOT_VADDRS[pidx][p];
            used += 1;
        }
        SLOT_PAGE_COUNT[cidx] = used;
        SLOT_VMAS[cidx] = SLOT_VMAS[pidx];
        Ok(())
    }

    unsafe fn save_loaded_slot() {
        let slot = LOADED_SLOT;
        if slot < 0 || (slot as usize) >= MAX_MEM_SLOTS || !SLOT_USED[slot as usize] {
            LOADED_SLOT = -1;
            return;
        }
        let idx = slot as usize;
        let _ = capture_into_slot(
            slot as u8,
            SLOT_IMAGE_END[idx],
            SLOT_BRK_START[idx],
            SLOT_BRK[idx],
        );
    }

    /// Saves the outgoing live user image and restores the incoming one on context switch.
    ///
    /// Kernel threads leaving the user image resident do not trigger copies; the loaded slot
    /// is preserved until another user slot must be restored.
    ///
    /// # Safety
    /// Callers must hold `SCHEDULER_LOCK` and run on the switching CPU core.
    pub unsafe fn switch_user_memory(current_idx: usize, next_idx: usize) {
        if current_idx == next_idx {
            return;
        }
        if let Some(ref cur) = TASKS[current_idx] {
            if cur.is_user
                && (cur.mem_slot as usize) < MAX_MEM_SLOTS
                && SLOT_USED[cur.mem_slot as usize]
                && LOADED_SLOT == cur.mem_slot as i32
            {
                SLOT_BRK[cur.mem_slot as usize] = cur.program_break;
            }
        }

        let next_slot = match TASKS[next_idx] {
            Some(ref t) if t.is_user => Some(t.mem_slot),
            _ => None,
        };

        if let Some(slot) = next_slot {
            if slot as i32 != LOADED_SLOT {
                if LOADED_SLOT >= 0 {
                    save_loaded_slot();
                }
                if let Some(ref task) = TASKS[next_idx] {
                    if (slot as usize) < MAX_MEM_SLOTS {
                        SLOT_BRK[slot as usize] = task.program_break;
                    }
                }
                if restore_from_slot(slot).is_ok() {
                    LOADED_SLOT = slot as i32;
                }
            }
        }
    }

    /// Tears down all non-zero user tasks and releases all process image slots.
    ///
    /// # Safety
    /// Must run from Ring 0 task 0 context without holding `SCHEDULER_LOCK`.
    pub unsafe fn cleanup_user_tasks_except0() {
        let _guard = SCHEDULER_LOCK.lock();
        for i in 1..MAX_TASKS {
            let is_user = TASKS[i].as_ref().map(|t| t.is_user).unwrap_or(false);
            if is_user {
                release_task_slot(i);
                if let Some(ref mut task) = TASKS[i] {
                    if task.stack_addr != 0 {
                        pmm::free_contiguous_frames(task.stack_addr, TASK_STACK_PAGES);
                        task.stack_addr = 0;
                    }
                }
                crate::scheduler::work_stealing::mark_task_dequeued(i);
                crate::cgroups::release_task_cgroup_accounting(i);
                TASKS[i] = None;
            }
        }
        if LOADED_SLOT >= 0 && (LOADED_SLOT as usize) < MAX_MEM_SLOTS {
            release_slot(LOADED_SLOT as u8);
        }
        LOADED_SLOT = -1;
        for slot in 0..MAX_MEM_SLOTS {
            if SLOT_USED[slot] {
                release_slot(slot as u8);
            }
        }
        if let Some(ref mut task) = TASKS[0] {
            task.mem_slot = 0;
            task.mem_owner = false;
            task.state = TaskState::Running;
            task.on_cpu = true;
        }
        *(&mut *core::ptr::addr_of_mut!(VMA_TABLE)) = [Vma::empty(); MAX_VMAS];
        CURRENT_TASK_IDX = 0;
    }

    unsafe fn slot_page_for_write(slot: u8, vaddr: u64) -> Option<u64> {
        let idx = slot as usize;
        if idx >= MAX_MEM_SLOTS || !SLOT_USED[idx] {
            return None;
        }
        let page = vaddr & !(pmm::PAGE_SIZE - 1);
        for p in 0..SLOT_PAGE_COUNT[idx] {
            if SLOT_VADDRS[idx][p] == page {
                return Some(SLOT_PAGES[idx][p].as_mut_ptr() as u64 + (vaddr - page));
            }
        }
        None
    }

    /// Returns the stored image end for snapshot `slot` or zero when unallocated.
    ///
    /// # Safety
    /// Callers must serialize snapshot state.
    pub unsafe fn image_end_for_slot(slot: u8) -> u64 {
        let idx = slot as usize;
        if idx < MAX_MEM_SLOTS && SLOT_USED[idx] {
            SLOT_IMAGE_END[idx]
        } else {
            0
        }
    }

    /// Clones the current i686 process or thread from the `int 0x80` register snapshot.
    ///
    /// # Safety
    /// Callers must invoke from a Ring 3 syscall context with `CURRENT_TASK_IDX` valid,
    /// `SCHEDULER_LOCK` unheld and the live user image resident in flat memory.
    pub unsafe fn clone_current_task(
        flags: u64,
        child_stack: u64,
        ptid: u64,
        ctid: u64,
        newtls: u64,
    ) -> Result<usize, &'static str> {
        let is_thread = (flags & CLONE_THREAD) != 0;
        let shares_vm = (flags & CLONE_VM) != 0 || is_thread;
        let snap = keira_arch::cpu::get_i686_user_ctx();

        let slot_idx = {
            let _guard = SCHEDULER_LOCK.lock();
            let parent_idx = CURRENT_TASK_IDX;

            let mut chosen_slot = 0usize;
            let mut found = false;
            for (i, slot) in TASKS.iter().enumerate().take(MAX_TASKS).skip(1) {
                if slot.is_none() {
                    chosen_slot = i;
                    found = true;
                    break;
                }
            }
            if !found {
                reap_orphaned_zombies_locked();
                for (i, slot) in TASKS.iter().enumerate().take(MAX_TASKS).skip(1) {
                    if slot.is_none() {
                        chosen_slot = i;
                        found = true;
                        break;
                    }
                }
            }
            if !found {
                return Err("Scheduler Error: Max tasks reached");
            }

            let ptr = &raw const TASKS;
            if let Some(ref parent) = (*ptr)[parent_idx] {
                if parent.is_user
                    && user_task_count(parent.uid)
                        >= parent.rlimits[crate::rlimit::RLIMIT_NPROC].cur
                {
                    return Err(ERR_RLIMIT_NPROC);
                }

                let parent_slot = parent.mem_slot;
                let parent_image_end = image_end_for_slot(parent_slot);
                let parent_brk_start = parent.program_break_start;
                let parent_brk = parent.program_break;

                let child_mem_slot = if shares_vm {
                    parent_slot
                } else {
                    // Ensure the parent's snapshot is current before cloning it for the child.
                    if (parent_slot as usize) < MAX_MEM_SLOTS && SLOT_USED[parent_slot as usize] {
                        if let Err(e) = capture_into_slot(
                            parent_slot,
                            parent_image_end,
                            parent_brk_start,
                            parent_brk,
                        ) {
                            return Err(e);
                        }
                    }
                    let s = alloc_slot().ok_or("No free i686 process memory slots")?;
                    SLOT_IMAGE_END[s as usize] = parent_image_end;
                    SLOT_BRK_START[s as usize] = parent_brk_start;
                    SLOT_BRK[s as usize] = parent_brk;
                    if let Err(e) = clone_slot_from_parent(s, parent_slot) {
                        release_slot(s);
                        return Err(e);
                    }
                    s
                };

                let stack_frame = pmm::alloc_contiguous_frames(TASK_STACK_PAGES)
                    .ok_or("Out of memory for child stack")?;
                let stack_top = stack_frame + TASK_STACK_SIZE;
                let context_size = core::mem::size_of::<InterruptContext>() as u64;
                let child_context_ptr = (stack_top - context_size) as *mut InterruptContext;

                (*child_context_ptr).rdi = snap[5] as u32;
                (*child_context_ptr).rsi = snap[4] as u32;
                (*child_context_ptr).rbp = snap[0] as u32;
                (*child_context_ptr).esp_padding = 0;
                (*child_context_ptr).rbx = snap[1] as u32;
                (*child_context_ptr).rdx = snap[3] as u32;
                (*child_context_ptr).rcx = snap[2] as u32;
                (*child_context_ptr).rax = 0;
                (*child_context_ptr).rip = snap[6] as u32;
                (*child_context_ptr).cs = 0x1B;
                (*child_context_ptr).rflags = ((snap[8] as u32) | 0x202) & !0x100;
                (*child_context_ptr).rsp = if child_stack != 0 {
                    child_stack as u32
                } else {
                    snap[7] as u32
                };
                (*child_context_ptr).ss = 0x23;

                let tgid = if is_thread { parent.tgid } else { chosen_slot };
                let parent_id = if is_thread {
                    parent.parent_id
                } else {
                    parent_idx
                };
                let clear_child_tid = if (flags & CLONE_CHILD_CLEARTID) != 0 {
                    ctid
                } else {
                    0
                };
                let tls = if (flags & CLONE_SETTLS) != 0 {
                    newtls
                } else {
                    parent.tls
                };
                let child_comm = if is_thread { [0u8; 32] } else { parent.comm };
                let child_cmdline = if is_thread {
                    [0u8; 128]
                } else {
                    parent.cmdline
                };

                let child_task = Task {
                    id: chosen_slot,
                    name: if is_thread {
                        "clone_thread"
                    } else {
                        "fork_child"
                    },
                    comm: child_comm,
                    comm_len: if is_thread { 0 } else { parent.comm_len },
                    cmdline: child_cmdline,
                    cmdline_len: if is_thread { 0 } else { parent.cmdline_len },
                    rsp: child_context_ptr as u64,
                    stack_addr: stack_frame,
                    state: TaskState::Ready,
                    fds: parent.fds,
                    program_break: parent.program_break,
                    program_break_start: parent.program_break_start,
                    cwd: parent.cwd,
                    cwd_len: parent.cwd_len,
                    parent_id,
                    pml4_phys: parent.pml4_phys,
                    exit_code: 0,
                    is_user: parent.is_user,
                    uid: parent.uid,
                    gid: parent.gid,
                    euid: parent.euid,
                    egid: parent.egid,
                    saved_sigcontext: None,
                    signal_mask: parent.signal_mask,
                    pending_signals: 0,
                    is_orphan: false,
                    tgid,
                    is_thread,
                    clear_child_tid,
                    tls,
                    cpu_ticks: 0,
                    switches: 0,
                    stack_aslr_offset: parent.stack_aslr_offset,
                    mmap_aslr_offset: parent.mmap_aslr_offset,
                    brk_aslr_offset: parent.brk_aslr_offset,
                    rlimits: parent.rlimits,
                    seccomp: parent.seccomp,
                    pgid: parent.pgid,
                    sid: parent.sid,
                    on_cpu: false,
                    cgroup_id: parent.cgroup_id,
                    cgroup_charged_bytes: 0,
                    mem_slot: child_mem_slot,
                    mem_owner: !shares_vm,
                };

                crate::cgroups::attach_task_to_cgroup(parent.cgroup_id);
                TASKS[chosen_slot] = Some(child_task);

                if (flags & CLONE_PARENT_SETTID) != 0
                    && ptid != 0
                    && ptid.is_multiple_of(4)
                    && (0x1000..0xC000_0000).contains(&ptid)
                {
                    core::ptr::write_unaligned(ptid as *mut u32, chosen_slot as u32);
                }
                if (flags & CLONE_CHILD_SETTID) != 0
                    && ctid != 0
                    && ctid.is_multiple_of(4)
                    && (0x1000..0xC000_0000).contains(&ctid)
                {
                    if shares_vm {
                        core::ptr::write_unaligned(ctid as *mut u32, chosen_slot as u32);
                    } else if let Some(addr) = slot_page_for_write(child_mem_slot, ctid) {
                        core::ptr::write_unaligned(addr as *mut u32, chosen_slot as u32);
                    }
                }
                chosen_slot
            } else {
                return Err("Scheduler Error: Parent task invalid");
            }
        };

        let core_id = keira_arch::cpu::get_current_core_id();
        crate::scheduler::work_stealing::push_local(core_id, slot_idx);
        Ok(slot_idx)
    }
}

#[cfg(not(target_arch = "x86"))]
pub mod snapshots {
    /// No-op snapshot hooks on paging architectures that use per-process page tables.
    ///
    /// # Safety
    ///
    /// Caller must serialize `TASKS` access; this target ignores the request.
    pub unsafe fn begin_user_process(
        _task_idx: usize,
        _image_end: u64,
        _brk_start: u64,
        _brk: u64,
    ) -> Result<u8, &'static str> {
        Ok(0)
    }

    /// No-op snapshot release on paging architectures.
    ///
    /// # Safety
    ///
    /// Caller must serialize `TASKS` access; this target ignores the request.
    pub unsafe fn release_task_slot(_task_idx: usize) {}

    /// No-op memory switch on paging architectures.
    ///
    /// # Safety
    ///
    /// Caller must hold scheduler serialization; this target ignores the request.
    pub unsafe fn switch_user_memory(_current_idx: usize, _next_idx: usize) {}

    /// No-op clone helper on paging architectures.
    ///
    /// # Safety
    ///
    /// Caller must serialize scheduler access; this target ignores the request.
    pub unsafe fn clone_current_task(
        _flags: u64,
        _child_stack: u64,
        _ptid: u64,
        _ctid: u64,
        _newtls: u64,
    ) -> Result<usize, &'static str> {
        Err("Scheduler: i686 clone path unavailable")
    }

    /// No-op user task cleanup on paging architectures.
    ///
    /// # Safety
    ///
    /// Caller must serialize `TASKS` access; this target ignores the request.
    pub unsafe fn cleanup_user_tasks_except0() {}

    /// No-op image-end lookup on paging architectures.
    ///
    /// # Safety
    ///
    /// Caller must serialize snapshot state; this target ignores the request.
    pub unsafe fn image_end_for_slot(_slot: u8) -> u64 {
        0
    }
}

pub use self::snapshots::*;
