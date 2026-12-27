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

//! io_uring runtime execution engine and async operation processing.

pub mod types {
    use core::sync::atomic::{AtomicU32, Ordering};

    use crate::uring::cq::entry::CompletionQueueEntry;
    use crate::uring::cq::ring::IoCqringOffsets;
    use crate::uring::sq::entry::SubmissionQueueEntry;
    use crate::uring::sq::ring::IoSqringOffsets;

    pub const IORING_OP_NOP: u8 = 0;
    pub const IORING_OP_READV: u8 = 1;
    pub const IORING_OP_WRITEV: u8 = 2;
    pub const IORING_OP_FSYNC: u8 = 3;
    pub const IORING_OP_READ_FIXED: u8 = 4;
    pub const IORING_OP_WRITE_FIXED: u8 = 5;
    pub const IORING_OP_POLL_ADD: u8 = 6;
    pub const IORING_OP_POLL_REMOVE: u8 = 7;
    pub const IORING_OP_SYNC_FILE_RANGE: u8 = 8;
    pub const IORING_OP_SENDMSG: u8 = 9;
    pub const IORING_OP_RECVMSG: u8 = 10;
    pub const IORING_OP_TIMEOUT: u8 = 11;
    pub const IORING_OP_CLOSE: u8 = 19;
    pub const IORING_OP_STATX: u8 = 21;
    pub const IORING_OP_READ: u8 = 22;
    pub const IORING_OP_WRITE: u8 = 23;

    pub const IORING_SETUP_IOPOLL: u32 = 1 << 0;
    pub const IORING_SETUP_SQPOLL: u32 = 1 << 1;
    pub const IORING_SETUP_SQ_AFF: u32 = 1 << 2;
    pub const IORING_SETUP_CQSIZE: u32 = 1 << 3;
    pub const IORING_SETUP_CLAMP: u32 = 1 << 4;
    pub const IORING_SETUP_ATTACH_WQ: u32 = 1 << 5;

    pub const IORING_ENTER_GETEVENTS: u32 = 1 << 0;
    pub const IORING_ENTER_SQ_WAKEUP: u32 = 1 << 1;
    pub const IORING_ENTER_SQ_WAIT: u32 = 1 << 2;

    pub const IORING_FEAT_SINGLE_MMAP: u32 = 1 << 0;
    pub const IORING_FEAT_NODROP: u32 = 1 << 1;
    pub const IORING_FEAT_SUBMIT_STABLE: u32 = 1 << 2;

    pub const MAX_IO_URING_INSTANCES: usize = 8;
    pub const MAX_RING_ENTRIES: usize = 64;

    #[repr(C)]
    #[derive(Copy, Clone, Debug, Default)]
    pub struct IoUringParams {
        pub sq_entries: u32,
        pub cq_entries: u32,
        pub flags: u32,
        pub sq_thread_cpu: u32,
        pub sq_thread_idle: u32,
        pub features: u32,
        pub wq_fd: u32,
        pub resv: [u32; 3],
        pub sq_off: IoSqringOffsets,
        pub cq_off: IoCqringOffsets,
    }

    pub struct IoUringRing {
        pub id: u32,
        pub in_use: bool,
        pub flags: u32,
        pub sq_entries: u32,
        pub cq_entries: u32,
        pub sq_mask: u32,
        pub cq_mask: u32,
        pub owner_pid: usize,
        pub pml4_phys: u64,
        pub sq_frame: u64,
        pub cq_frame: u64,
        pub user_sq_va: u64,
        pub user_cq_va: u64,

        pub sq_head: AtomicU32,
        pub sq_tail: AtomicU32,
        pub cq_head: AtomicU32,
        pub cq_tail: AtomicU32,

        pub sqes: [SubmissionQueueEntry; MAX_RING_ENTRIES],
        pub cqes: [CompletionQueueEntry; MAX_RING_ENTRIES],

        pub submitted_count: AtomicU32,
        pub completed_count: AtomicU32,
        pub overflow_count: AtomicU32,
    }

    pub type IoUringInstance = IoUringRing;

    impl IoUringRing {
        pub const fn new(id: u32) -> Self {
            Self {
                id,
                in_use: false,
                flags: 0,
                sq_entries: 0,
                cq_entries: 0,
                sq_mask: 0,
                cq_mask: 0,
                owner_pid: 0,
                pml4_phys: 0,
                sq_frame: 0,
                cq_frame: 0,
                user_sq_va: 0,
                user_cq_va: 0,
                sq_head: AtomicU32::new(0),
                sq_tail: AtomicU32::new(0),
                cq_head: AtomicU32::new(0),
                cq_tail: AtomicU32::new(0),
                sqes: [SubmissionQueueEntry {
                    opcode: 0,
                    flags: 0,
                    ioprio: 0,
                    fd: -1,
                    off: 0,
                    addr: 0,
                    len: 0,
                    rw_flags: 0,
                    user_data: 0,
                    buf_index: 0,
                    personality: 0,
                    splice_fd_in: -1,
                    pad2: [0; 2],
                }; MAX_RING_ENTRIES],
                cqes: [CompletionQueueEntry {
                    user_data: 0,
                    res: 0,
                    flags: 0,
                }; MAX_RING_ENTRIES],
                submitted_count: AtomicU32::new(0),
                completed_count: AtomicU32::new(0),
                overflow_count: AtomicU32::new(0),
            }
        }

        /// Reset ring state for new setup.
        pub fn reset(&mut self, entries: u32, flags: u32) {
            let actual_sq = entries
                .clamp(1, MAX_RING_ENTRIES as u32)
                .next_power_of_two();
            let actual_cq = (actual_sq * 2).clamp(2, MAX_RING_ENTRIES as u32);

            self.in_use = true;
            self.flags = flags;
            self.sq_entries = actual_sq;
            self.cq_entries = actual_cq;
            self.sq_mask = actual_sq - 1;
            self.cq_mask = actual_cq - 1;

            self.sq_head.store(0, Ordering::Relaxed);
            self.sq_tail.store(0, Ordering::Relaxed);
            self.cq_head.store(0, Ordering::Relaxed);
            self.cq_tail.store(0, Ordering::Relaxed);

            self.submitted_count.store(0, Ordering::Relaxed);
            self.completed_count.store(0, Ordering::Relaxed);
            self.overflow_count.store(0, Ordering::Relaxed);

            for sqe in self.sqes.iter_mut() {
                *sqe = SubmissionQueueEntry::default();
            }
            for cqe in self.cqes.iter_mut() {
                *cqe = CompletionQueueEntry::default();
            }
        }
    }
}

pub mod runtime {
    use core::sync::atomic::Ordering;

    use crate::uring::cq::entry::CompletionQueueEntry;
    use crate::uring::engine::types::*;
    use crate::uring::sq::entry::SubmissionQueueEntry;

    pub static mut RINGS: [IoUringRing; MAX_IO_URING_INSTANCES] = [
        IoUringRing::new(0),
        IoUringRing::new(1),
        IoUringRing::new(2),
        IoUringRing::new(3),
        IoUringRing::new(4),
        IoUringRing::new(5),
        IoUringRing::new(6),
        IoUringRing::new(7),
    ];

    pub static mut SQ_ENTRIES: [SubmissionQueueEntry; 32] = [SubmissionQueueEntry {
        opcode: 0,
        flags: 0,
        ioprio: 0,
        fd: -1,
        off: 0,
        addr: 0,
        len: 0,
        rw_flags: 0,
        user_data: 0,
        buf_index: 0,
        personality: 0,
        splice_fd_in: -1,
        pad2: [0; 2],
    }; 32];

    pub static mut CQ_ENTRIES: [CompletionQueueEntry; 32] = [CompletionQueueEntry {
        user_data: 0,
        res: 0,
        flags: 0,
    }; 32];

    static ALLOC_LOCK: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

    fn lock_alloc() {
        while ALLOC_LOCK
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            core::hint::spin_loop();
        }
    }

    fn unlock_alloc() {
        ALLOC_LOCK.store(false, Ordering::Release);
    }

    pub fn setup_ring_ext(entries: u32, params_ptr: u64) -> Result<u64, &'static str> {
        if entries == 0 || entries > (MAX_RING_ENTRIES as u32 * 2) {
            return Err("Invalid entry count");
        }

        // SAFETY: `lock_alloc()` reserves an exclusive `RINGS` slot; `params_ptr` (if non-null)
        // is valid for `IoUringParams` and PMM ring frames are 4 KiB before VMM mapping.
        unsafe {
            lock_alloc();
            let mut chosen_slot = None;
            for (idx, r) in RINGS.iter_mut().enumerate() {
                if !r.in_use {
                    r.in_use = true;
                    chosen_slot = Some(idx);
                    break;
                }
            }
            unlock_alloc();

            let slot_idx = match chosen_slot {
                Some(idx) => idx,
                None => return Err("Out of io_uring slots"),
            };

            let ring = &mut RINGS[slot_idx];
            ring.reset(entries, 0);

            #[cfg(target_os = "none")]
            {
                ring.owner_pid = keira_task::scheduler::CURRENT_TASK_IDX;
            }

            if params_ptr != 0 {
                let params = params_ptr as *mut IoUringParams;
                (*params).sq_entries = ring.sq_entries;
                (*params).cq_entries = ring.cq_entries;
                (*params).flags = ring.flags;
                (*params).features =
                    IORING_FEAT_SINGLE_MMAP | IORING_FEAT_NODROP | IORING_FEAT_SUBMIT_STABLE;
                (*params).sq_thread_cpu = 0;
                (*params).sq_thread_idle = 0;
                (*params).wq_fd = 0;

                (*params).sq_off.head = 0;
                (*params).sq_off.tail = 4;
                (*params).sq_off.ring_mask = 8;
                (*params).sq_off.ring_entries = 12;
                (*params).sq_off.flags = 16;
                (*params).sq_off.dropped = 20;
                (*params).sq_off.array = 24;
                (*params).sq_off.resv1 = 0;
                (*params).sq_off.user_addr = core::ptr::addr_of!(ring.sqes) as u64;
                (*params).sq_off.pad = [0; 2];

                (*params).cq_off.head = 0;
                (*params).cq_off.tail = 4;
                (*params).cq_off.ring_mask = 8;
                (*params).cq_off.ring_entries = 12;
                (*params).cq_off.overflow = 16;
                (*params).cq_off.cqes = 20;
                (*params).cq_off.flags = 24;
                (*params).cq_off.resv1 = 0;
                (*params).cq_off.user_addr = core::ptr::addr_of!(ring.cqes) as u64;
                (*params).cq_off.pad = [0; 2];

                #[cfg(all(target_os = "none", target_arch = "x86"))]
                {
                    // i686 runs in flat Protected Mode (CR0.PG = 0), so Ring 3 addresses are
                    // physical addresses. Expose the per-ring kernel BSS SQE/CQE backing arrays
                    // directly as the user ring pages without allocating page-table mappings.
                    let sq_va = core::ptr::addr_of_mut!(ring.sqes) as u64;
                    let cq_va = core::ptr::addr_of_mut!(ring.cqes) as u64;
                    ring.pml4_phys = 0;
                    ring.sq_frame = 0;
                    ring.cq_frame = 0;
                    ring.user_sq_va = sq_va;
                    ring.user_cq_va = cq_va;
                    (*params).sq_off.user_addr = sq_va;
                    (*params).cq_off.user_addr = cq_va;
                }

                #[cfg(all(
                    target_os = "none",
                    not(any(target_arch = "x86_64", target_arch = "x86"))
                ))]
                {
                    let _ = params;
                    lock_alloc();
                    ring.in_use = false;
                    unlock_alloc();
                    return Err("io_uring user ring mapping unsupported on this architecture");
                }

                #[cfg(all(target_os = "none", target_arch = "x86_64"))]
                {
                    let sq_frame = match keira_mem::pmm::alloc_frame() {
                        Some(f) => f,
                        None => {
                            lock_alloc();
                            ring.in_use = false;
                            unlock_alloc();
                            return Err("Out of memory for SQ ring");
                        }
                    };
                    let cq_frame = match keira_mem::pmm::alloc_frame() {
                        Some(f) => f,
                        None => {
                            keira_mem::pmm::free_frame(sq_frame);
                            lock_alloc();
                            ring.in_use = false;
                            unlock_alloc();
                            return Err("Out of memory for CQ ring");
                        }
                    };

                    core::ptr::write_bytes(
                        sq_frame as *mut u8,
                        0,
                        keira_mem::pmm::PAGE_SIZE as usize,
                    );
                    core::ptr::write_bytes(
                        cq_frame as *mut u8,
                        0,
                        keira_mem::pmm::PAGE_SIZE as usize,
                    );

                    let user_sq_va = 0x0000_6800_0000u64 + (slot_idx as u64) * 0x2000;
                    let user_cq_va = user_sq_va + 0x1000;
                    let map_flags = keira_mem::vmm::PAGE_USER
                        | keira_mem::vmm::PAGE_WRITABLE
                        | keira_mem::vmm::PAGE_PRESENT;

                    if keira_mem::vmm::map_page(user_sq_va, sq_frame, map_flags).is_err() {
                        keira_mem::pmm::free_frame(sq_frame);
                        keira_mem::pmm::free_frame(cq_frame);
                        lock_alloc();
                        ring.in_use = false;
                        unlock_alloc();
                        return Err("Failed to map SQ ring page");
                    }
                    if keira_mem::vmm::map_page(user_cq_va, cq_frame, map_flags).is_err() {
                        let _ = keira_mem::vmm::unmap_page(user_sq_va);
                        keira_arch::cpu::invlpg(user_sq_va as usize);
                        keira_mem::pmm::free_frame(sq_frame);
                        keira_mem::pmm::free_frame(cq_frame);
                        lock_alloc();
                        ring.in_use = false;
                        unlock_alloc();
                        return Err("Failed to map CQ ring page");
                    }

                    keira_arch::cpu::invlpg(user_sq_va as usize);
                    keira_arch::cpu::invlpg(user_cq_va as usize);

                    ring.pml4_phys = keira_mem::vmm::active_pml4();
                    ring.sq_frame = sq_frame;
                    ring.cq_frame = cq_frame;
                    ring.user_sq_va = user_sq_va;
                    ring.user_cq_va = user_cq_va;
                    (*params).sq_off.user_addr = user_sq_va;
                    (*params).cq_off.user_addr = user_cq_va;
                }
            }

            Ok(slot_idx as u64)
        }
    }

    pub fn setup_ring(entries: u32) -> Result<u64, &'static str> {
        setup_ring_ext(entries, 0)
    }

    /// Validates that an `io_uring` data buffer resides in user virtual memory.
    fn is_valid_user_buf(addr: u64, len: usize, require_writable: bool) -> bool {
        if len == 0 {
            return true;
        }
        #[cfg(not(test))]
        {
            if addr < 0x1_0000 {
                return false;
            }
            let end = match addr.checked_add(len as u64) {
                Some(e) => e,
                None => return false,
            };
            #[cfg(target_arch = "x86_64")]
            {
                if end > 0x0000_7FFF_FFFF_FFFF {
                    return false;
                }
                #[cfg(target_os = "none")]
                {
                    let page_size = keira_mem::pmm::PAGE_SIZE;
                    let mut page = addr & !(page_size - 1);
                    let page_end = match end.checked_add(page_size - 1) {
                        Some(p) => p & !(page_size - 1),
                        None => return false,
                    };
                    while page < page_end {
                        // SAFETY: Ring 0 page walk uses valid identity-mapped PML4/PT frames.
                        if !unsafe { keira_mem::vmm::is_user_page_mapped(page, require_writable) } {
                            return false;
                        }
                        page += page_size;
                    }
                }
                let _ = require_writable;
                true
            }
            #[cfg(target_arch = "x86")]
            {
                let _ = require_writable;
                end <= 0xBFFF_FFFF
            }
            #[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
            {
                let _ = (end, require_writable);
                true
            }
        }
        #[cfg(test)]
        {
            let _ = (addr, require_writable);
            addr != 0
        }
    }

    pub fn close_ring(ring_id: u32) -> Result<(), &'static str> {
        let slot = ring_id as usize;
        if slot >= MAX_IO_URING_INSTANCES {
            return Err("Invalid ring descriptor");
        }
        // SAFETY: `slot` is bounds-checked and `lock_alloc()` serializes ring teardown.
        unsafe {
            lock_alloc();
            if !RINGS[slot].in_use {
                unlock_alloc();
                return Err("Ring not initialized");
            }
            #[cfg(all(target_os = "none", target_arch = "x86_64"))]
            {
                let active = keira_mem::vmm::active_pml4();
                let ring_pml4 = RINGS[slot].pml4_phys;
                if RINGS[slot].sq_frame != 0 {
                    if ring_pml4 != 0 {
                        if ring_pml4 != active {
                            keira_mem::vmm::switch_address_space(ring_pml4);
                        }
                        let _ = keira_mem::vmm::unmap_page(RINGS[slot].user_sq_va);
                        keira_arch::cpu::invlpg(RINGS[slot].user_sq_va as usize);
                        let _ = keira_mem::vmm::unmap_page(RINGS[slot].user_cq_va);
                        keira_arch::cpu::invlpg(RINGS[slot].user_cq_va as usize);
                        if ring_pml4 != active {
                            keira_mem::vmm::switch_address_space(active);
                        }
                    }
                    keira_mem::pmm::free_frame(RINGS[slot].sq_frame);
                }
                if RINGS[slot].cq_frame != 0 {
                    keira_mem::pmm::free_frame(RINGS[slot].cq_frame);
                }
            }
            RINGS[slot].sq_frame = 0;
            RINGS[slot].cq_frame = 0;
            RINGS[slot].user_sq_va = 0;
            RINGS[slot].user_cq_va = 0;
            RINGS[slot].pml4_phys = 0;
            RINGS[slot].owner_pid = 0;
            RINGS[slot].in_use = false;
            unlock_alloc();
            Ok(())
        }
    }

    /// Releases any active `io_uring` instances owned by `pid` during task teardown.
    pub fn cleanup_rings_for_pid(pid: usize) {
        let mut to_close = [false; MAX_IO_URING_INSTANCES];
        // SAFETY: Reads ring ownership flags before calling `close_ring` without holding `&RINGS`.
        unsafe {
            for (slot, flag) in to_close.iter_mut().enumerate() {
                if RINGS[slot].in_use && RINGS[slot].owner_pid == pid {
                    *flag = true;
                }
            }
        }
        for (slot, should_close) in to_close.iter().enumerate() {
            if *should_close {
                let _ = close_ring(slot as u32);
            }
        }
    }

    pub fn process_single_sqe(sqe: &SubmissionQueueEntry) -> CompletionQueueEntry {
        let mut cqe = CompletionQueueEntry {
            user_data: sqe.user_data,
            res: 0,
            flags: 0,
        };

        match sqe.opcode {
            IORING_OP_NOP => {
                cqe.res = 0;
            }
            IORING_OP_READ => {
                let fd = sqe.fd;
                let buf_ptr = sqe.addr as *mut u8;
                let len = sqe.len as usize;
                let off = sqe.off;

                if !is_valid_user_buf(sqe.addr, len, true) {
                    cqe.res = -14; // -EFAULT
                    return cqe;
                }

                if fd < 0 {
                    cqe.res = -9; // -EBADF
                    return cqe;
                }

                if len == 0 {
                    cqe.res = 0;
                    return cqe;
                }

                if fd == 0 {
                    // SAFETY: `is_valid_user_buf` verified `buf_ptr` covers `len` mapped writable
                    // user bytes with no address wrap.
                    let dest = unsafe { core::slice::from_raw_parts_mut(buf_ptr, len) };
                    let mut count = 0;
                    while count < len {
                        // SAFETY: Serialized Ring 0 syscall read consumes from PS/2 input queue.
                        let maybe_ch = unsafe { keira_io::ps2::pop_input_char() };
                        if let Some(ch) = maybe_ch {
                            dest[count] = ch;
                            count += 1;
                        } else if keira_io::serial::has_byte() {
                            let ch = keira_io::serial::read_byte();
                            if ch != 0 {
                                dest[count] = ch;
                                count += 1;
                            } else {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                    cqe.res = count as i32;
                    return cqe;
                }

                // SAFETY: `is_valid_user_buf` validated `buf_ptr..+len` and Ring 0 syscall context
                // serializes access to `CURRENT_TASK_IDX`, `TASKS` and pipe state.
                unsafe {
                    let task_idx = keira_task::scheduler::CURRENT_TASK_IDX;
                    if let Some(ref mut task) = keira_task::scheduler::TASKS[task_idx] {
                        if (fd as usize) < task.fds.len() && task.fds[fd as usize].is_open {
                            let f_desc = &mut task.fds[fd as usize];
                            if f_desc.is_pipe {
                                if !f_desc.pipe_write {
                                    let dest = core::slice::from_raw_parts_mut(buf_ptr, len);
                                    let bytes = if f_desc.pipe_id != 0 {
                                        crate::pipe::read_pipe_channel(f_desc.pipe_id, dest)
                                            .unwrap_or(0)
                                    } else {
                                        crate::pipe::read_pipe(dest)
                                    };
                                    cqe.res = bytes as i32;
                                    return cqe;
                                }
                                cqe.res = -9; // -EBADF
                                return cqe;
                            }

                            let path_len = f_desc.path_len.min(f_desc.path.len());
                            if let Ok(path_str) = core::str::from_utf8(&f_desc.path[..path_len]) {
                                let dest = core::slice::from_raw_parts_mut(buf_ptr, len);
                                let actual_offset = if off != 0 { off } else { f_desc.offset };
                                match keira_fs::vfs::read_file_offset(path_str, actual_offset, dest)
                                {
                                    Ok(bytes_read) => {
                                        if off == 0 {
                                            f_desc.offset += bytes_read as u64;
                                        }
                                        cqe.res = bytes_read as i32;
                                    }
                                    Err(_) => {
                                        cqe.res = -5; // -EIO
                                    }
                                }
                                return cqe;
                            }
                        }
                    }
                }

                cqe.res = -9; // -EBADF
            }
            IORING_OP_WRITE => {
                let fd = sqe.fd;
                let buf_ptr = sqe.addr as *const u8;
                let len = sqe.len as usize;
                let off = sqe.off;

                if !is_valid_user_buf(sqe.addr, len, false) {
                    cqe.res = -14; // -EFAULT
                    return cqe;
                }

                if fd < 0 {
                    cqe.res = -9; // -EBADF
                    return cqe;
                }

                if len == 0 {
                    cqe.res = 0;
                    return cqe;
                }

                if fd == 1 || fd == 2 {
                    // SAFETY: `is_valid_user_buf` verified `buf_ptr` covers `len` mapped readable
                    // user bytes with no address wrap.
                    let src = unsafe { core::slice::from_raw_parts(buf_ptr, len) };
                    if let Ok(s) = core::str::from_utf8(src) {
                        keira_io::vga::print_str(s);
                    } else {
                        for &b in src {
                            keira_io::vga::putchar(b);
                        }
                    }
                    cqe.res = len as i32;
                    return cqe;
                }

                // SAFETY: `is_valid_user_buf` validated `buf_ptr..+len` and Ring 0 syscall context
                // serializes access to `CURRENT_TASK_IDX`, `TASKS` and pipe state.
                unsafe {
                    let task_idx = keira_task::scheduler::CURRENT_TASK_IDX;
                    if let Some(ref mut task) = keira_task::scheduler::TASKS[task_idx] {
                        if (fd as usize) < task.fds.len() && task.fds[fd as usize].is_open {
                            let f_desc = &mut task.fds[fd as usize];
                            if !f_desc.write_mode {
                                cqe.res = -9; // -EBADF
                                return cqe;
                            }
                            if f_desc.is_pipe {
                                if f_desc.pipe_write {
                                    let src = core::slice::from_raw_parts(buf_ptr, len);
                                    let bytes = if f_desc.pipe_id != 0 {
                                        crate::pipe::write_pipe_channel(f_desc.pipe_id, src)
                                            .unwrap_or(0)
                                    } else {
                                        crate::pipe::write_pipe(src)
                                    };
                                    cqe.res = bytes as i32;
                                    return cqe;
                                }
                                cqe.res = -9; // -EBADF
                                return cqe;
                            }

                            let path_len = f_desc.path_len.min(f_desc.path.len());
                            if let Ok(path_str) = core::str::from_utf8(&f_desc.path[..path_len]) {
                                let src = core::slice::from_raw_parts(buf_ptr, len);
                                let actual_offset = if off != 0 { off } else { f_desc.offset };
                                match keira_fs::vfs::write_file_offset(path_str, actual_offset, src)
                                {
                                    Ok(bytes_written) => {
                                        if off == 0 {
                                            f_desc.offset += bytes_written as u64;
                                        }
                                        cqe.res = bytes_written as i32;
                                    }
                                    Err(_) => {
                                        cqe.res = -5; // -EIO
                                    }
                                }
                                return cqe;
                            }
                        }
                    }
                }

                cqe.res = -9; // -EBADF
            }
            IORING_OP_FSYNC => {
                // SAFETY: Ring 0 syscall context serializes `SECTOR_CACHE` access during flush.
                unsafe {
                    let _ = keira_fs::flush_dirty_sectors();
                }
                cqe.res = 0;
            }
            IORING_OP_CLOSE => {
                let fd = sqe.fd;
                // SAFETY: Ring 0 syscall context serializes access to `CURRENT_TASK_IDX`,
                // `TASKS`, socket, pipe and file-lock tables during fd close.
                unsafe {
                    let task_idx = keira_task::scheduler::CURRENT_TASK_IDX;
                    if let Some(ref mut task) = keira_task::scheduler::TASKS[task_idx] {
                        let fd_idx = fd as usize;
                        if fd >= 0 && fd_idx < task.fds.len() && task.fds[fd_idx].is_open {
                            if task.fds[fd_idx].is_socket {
                                let _ = keira_net::socket::close_socket(
                                    task.fds[fd_idx].socket_id as u64,
                                );
                            } else if task.fds[fd_idx].is_pipe {
                                if task.fds[fd_idx].pipe_write {
                                    crate::pipe::close_pipe_write(task.fds[fd_idx].pipe_id);
                                } else {
                                    crate::pipe::close_pipe_read(task.fds[fd_idx].pipe_id);
                                }
                            } else if task.fds[fd_idx].write_mode {
                                let path_slice =
                                    &task.fds[fd_idx].path[..task.fds[fd_idx].path_len];
                                let other_open = (0..task.fds.len()).any(|i| {
                                    i != fd_idx
                                        && task.fds[i].is_open
                                        && task.fds[i].write_mode
                                        && &task.fds[i].path[..task.fds[i].path_len] == path_slice
                                });
                                if !other_open {
                                    if let Ok(path_str) = core::str::from_utf8(path_slice) {
                                        keira_fs::lock::release_lock(path_str, task_idx);
                                    }
                                }
                            }
                            task.fds[fd_idx] = keira_task::types::FileDescriptor::new();
                            cqe.res = 0;
                            return cqe;
                        }
                    }
                }
                cqe.res = -9; // -EBADF
            }
            _ => {
                cqe.res = -95; // -EOPNOTSUPP
            }
        }

        cqe
    }

    pub fn enter_ring_ext(
        ring_id: u32,
        to_submit: u32,
        _min_complete: u32,
        _flags: u32,
    ) -> Result<u64, &'static str> {
        let slot = ring_id as usize;
        if slot >= MAX_IO_URING_INSTANCES {
            return Err("Invalid ring descriptor");
        }

        // SAFETY: `slot` is bounds-checked and masked `sqe_idx`/`cqe_idx` fit within the
        // 4 KiB `sq_frame` and `cq_frame` pages of the active ring.
        unsafe {
            let ring = &mut RINGS[slot];
            if !ring.in_use {
                return Err("Ring not initialized");
            }
            if ring.owner_pid != 0 && ring.owner_pid != keira_task::scheduler::CURRENT_TASK_IDX {
                return Err("Permission denied");
            }

            let sq_head = ring.sq_head.load(Ordering::Acquire);
            let sq_tail = ring.sq_tail.load(Ordering::Acquire);

            let available = sq_tail.wrapping_sub(sq_head);

            let submit_count = if to_submit > 0 {
                to_submit.min(ring.sq_entries)
            } else if ring.sq_frame != 0 {
                0
            } else {
                available.min(ring.sq_entries)
            };

            let mut processed = 0u32;
            let mut curr_head = sq_head;

            while processed < submit_count {
                let sqe_idx = (curr_head & ring.sq_mask) as usize;
                let sqe = if ring.sq_frame != 0 {
                    *(ring.sq_frame as *const SubmissionQueueEntry).add(sqe_idx)
                } else {
                    ring.sqes[sqe_idx]
                };

                let cqe = process_single_sqe(&sqe);

                let cq_tail = ring.cq_tail.load(Ordering::Acquire);
                let cqe_idx = (cq_tail & ring.cq_mask) as usize;
                if ring.cq_frame != 0 {
                    *(ring.cq_frame as *mut CompletionQueueEntry).add(cqe_idx) = cqe;
                } else {
                    ring.cqes[cqe_idx] = cqe;
                }

                ring.cq_tail.fetch_add(1, Ordering::Release);
                curr_head = curr_head.wrapping_add(1);
                processed += 1;
            }

            ring.sq_head.store(curr_head, Ordering::Release);
            ring.submitted_count.fetch_add(processed, Ordering::Relaxed);
            ring.completed_count.fetch_add(processed, Ordering::Relaxed);

            Ok(processed as u64)
        }
    }

    pub fn enter_ring(to_submit: u32, min_complete: u32) -> Result<u32, &'static str> {
        match enter_ring_ext(0, to_submit, min_complete, 0) {
            Ok(count) => Ok(count as u32),
            Err(e) => Err(e),
        }
    }

    pub fn get_ring(id: u32) -> Option<&'static IoUringRing> {
        if (id as usize) < MAX_IO_URING_INSTANCES {
            // SAFETY: `id` is bounds-checked (`< MAX_IO_URING_INSTANCES`) without aliasing writes.
            unsafe {
                if RINGS[id as usize].in_use {
                    return Some(&RINGS[id as usize]);
                }
            }
        }
        None
    }

    pub fn get_ring_mut(id: u32) -> Option<&'static mut IoUringRing> {
        if (id as usize) < MAX_IO_URING_INSTANCES {
            // SAFETY: `id` is bounds-checked (`< MAX_IO_URING_INSTANCES`) with exclusive access.
            unsafe {
                if RINGS[id as usize].in_use {
                    return Some(&mut RINGS[id as usize]);
                }
            }
        }
        None
    }
}

pub use self::runtime::*;
pub use self::types::*;
