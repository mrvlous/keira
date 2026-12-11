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

//! Inter-process communication and synchronization system call handlers.

use keira_task::scheduler::{CURRENT_TASK_IDX, TASKS};
use keira_task::types::{FileDescriptor, MAX_FDS};

use crate::user_copy::{
    copy_to_user, copy_val_from_user, copy_val_to_user, errno_to_ret, read_user_string,
    validate_user_ptr, EAGAIN, EFAULT, EINVAL, EMFILE, ENOMEM,
};

/// Syscall 23: Create an anonymous unidirectional data channel (pipe).
pub fn handle_pipe(arg1: u64) -> u64 {
    handle_pipe2(arg1, 0)
}

/// Syscall 96: Create an anonymous pipe with POSIX flags (O_NONBLOCK, O_CLOEXEC).
pub fn handle_pipe2(arg1: u64, arg2: u64) -> u64 {
    let pipe_ptr = arg1;
    let flags = arg2 as u32;

    if (flags & !(keira_ipc::pipe::O_NONBLOCK | keira_ipc::pipe::O_CLOEXEC)) != 0 {
        return errno_to_ret(EINVAL);
    }

    let mut rd_slot = None;
    let mut wr_slot = None;

    // SAFETY: Syscall masks interrupts for `TASKS` and pipes; `[i32; 2]` matches `[u8; 8]` size.
    unsafe {
        let task = &mut TASKS[CURRENT_TASK_IDX];
        if let Some(t) = task {
            let max_open_limit =
                (t.rlimits[keira_task::rlimit::RLIMIT_NOFILE].cur as usize).min(MAX_FDS);
            for (i, fd_entry) in t.fds.iter().enumerate().take(max_open_limit).skip(3) {
                if !fd_entry.is_open {
                    if rd_slot.is_none() {
                        rd_slot = Some(i);
                    } else if wr_slot.is_none() {
                        wr_slot = Some(i);
                        break;
                    }
                }
            }

            if let (Some(rd), Some(wr)) = (rd_slot, wr_slot) {
                let pipe_id = match keira_ipc::pipe::create_pipe_channel(flags) {
                    Ok(id) => id,
                    Err(_) => return errno_to_ret(ENOMEM),
                };

                let mut rd_desc = FileDescriptor::new_pipe(pipe_id, false);
                let mut wr_desc = FileDescriptor::new_pipe(pipe_id, true);

                if (flags & keira_ipc::pipe::O_NONBLOCK) != 0 {
                    rd_desc.nonblocking = true;
                    wr_desc.nonblocking = true;
                }

                t.fds[rd] = rd_desc;
                t.fds[wr] = wr_desc;

                if pipe_ptr != 0 {
                    let fds_to_copy = [rd as i32, wr as i32];
                    let raw_bytes: [u8; 8] = core::mem::transmute(fds_to_copy);
                    if copy_to_user(pipe_ptr, &raw_bytes).is_err() {
                        keira_ipc::pipe::close_pipe_read(pipe_id);
                        keira_ipc::pipe::close_pipe_write(pipe_id);
                        t.fds[rd] = FileDescriptor::new();
                        t.fds[wr] = FileDescriptor::new();
                        return errno_to_ret(EFAULT);
                    }
                    return 0;
                } else {
                    return (rd as u64) | ((wr as u64) << 32);
                }
            }
        }
    }
    errno_to_ret(EMFILE)
}

/// Syscall 28: Allocates or locates a shared memory segment.
pub fn handle_shmget(arg1: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked so `SHM_TABLE` access is exclusive.
    match unsafe { keira_ipc::shm::create_shm(arg1 as usize) } {
        Ok(id) => id as u64,
        Err(_) => errno_to_ret(ENOMEM),
    }
}

/// Syscall 29: Attaches a shared memory segment into virtual memory.
pub fn handle_shmat(arg1: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked so `SHM_TABLE` access is exclusive.
    unsafe { keira_ipc::shm::get_shm_frame(arg1 as usize).unwrap_or(errno_to_ret(EINVAL)) }
}

/// Syscall 38: Initialize io_uring submission and completion queues.
pub fn handle_io_uring_setup(arg1: u64, arg2: u64) -> u64 {
    if arg2 == 0 {
        return keira_ipc::uring::setup_ring(arg1 as u32).unwrap_or(errno_to_ret(ENOMEM));
    }

    let size = core::mem::size_of::<keira_ipc::uring::IoUringParams>() as u64;
    // SAFETY: `arg2` is non-null; `validate_user_ptr` checks user bounds and writable mappings.
    if let Err(e) = unsafe { validate_user_ptr(arg2, size, true) } {
        return errno_to_ret(e);
    }
    // SAFETY: `arg2` was validated above and `IoUringParams` is a plain `Copy` repr(C) struct.
    let mut params = match unsafe { copy_val_from_user::<keira_ipc::uring::IoUringParams>(arg2) } {
        Ok(p) => p,
        Err(e) => return errno_to_ret(e),
    };

    match keira_ipc::uring::setup_ring_ext(
        arg1 as u32,
        (&mut params as *mut keira_ipc::uring::IoUringParams) as u64,
    ) {
        Ok(id) => {
            // SAFETY: `arg2` was validated writable above and `params` is an initialized struct.
            if unsafe { copy_val_to_user(arg2, &params) }.is_err() {
                let _ = keira_ipc::uring::close_ring(id as u32);
                return errno_to_ret(EFAULT);
            }
            id
        }
        Err(_) => errno_to_ret(ENOMEM),
    }
}

/// Syscall 39: Submit and wait for completions in io_uring.
pub fn handle_io_uring_enter(arg1: u64, arg2: u64, arg3: u64, arg4: u64) -> u64 {
    match keira_ipc::uring::enter_ring_ext(arg1 as u32, arg2 as u32, arg3 as u32, arg4 as u32) {
        Ok(count) => count,
        Err(_) => errno_to_ret(EINVAL),
    }
}

/// Wakes up to `count` tasks waiting on futex `uaddr` while `SCHEDULER_LOCK` is already held.
///
/// # Safety
/// Caller must hold `keira_task::scheduler::SCHEDULER_LOCK`.
pub unsafe fn wake_futex_tasks_locked(uaddr: usize, count: u32) -> u32 {
    let mut pids = [0u32; 16];
    let woken =
        keira_ipc::futex::futex_wake_pids(uaddr, count, 0xFFFF_FFFF, &mut pids).unwrap_or(0);
    let n = (woken as usize).min(pids.len());
    for &pid_u32 in &pids[..n] {
        let pid = pid_u32 as usize;
        if pid > 0 && pid < keira_task::scheduler::MAX_TASKS {
            let mut should_enqueue = false;
            if let Some(ref mut t) = keira_task::scheduler::TASKS[pid] {
                if t.state == keira_task::types::TaskState::Blocked {
                    t.state = keira_task::types::TaskState::Ready;
                    should_enqueue = true;
                }
            }
            if should_enqueue {
                let core_id = keira_arch::cpu::get_current_core_id();
                keira_task::scheduler::work_stealing::push_local(core_id, pid);
            }
        }
    }
    woken
}

/// Wakes up to `count` tasks waiting on futex `uaddr` and returns the woken count.
pub fn wake_futex_tasks(uaddr: usize, count: u32) -> u32 {
    let _guard = keira_task::scheduler::SCHEDULER_LOCK.lock();
    // SAFETY: `SCHEDULER_LOCK` is held across futex wakeup and task re-enqueuing.
    unsafe { wake_futex_tasks_locked(uaddr, count) }
}

/// Syscall 40: Fast user-space locking primitive.
pub fn handle_futex(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    if !arg1.is_multiple_of(4) {
        return errno_to_ret(EINVAL);
    }
    // SAFETY: `arg1` is 4-byte aligned; `validate_user_ptr` checks writable user pages.
    if let Err(e) = unsafe { validate_user_ptr(arg1, 4, true) } {
        return errno_to_ret(e);
    }
    let futex_op = arg2 as u32;
    let op = futex_op & 0x7F;
    let val = arg3 as u32;

    if op == keira_ipc::futex::FUTEX_WAKE {
        return wake_futex_tasks(arg1 as usize, val) as u64;
    }

    if op == keira_ipc::futex::FUTEX_WAIT {
        // SAFETY: `arg1` was validated above and `u32` is valid for any 4-byte pattern.
        let cur_val = match unsafe { copy_val_from_user::<u32>(arg1) } {
            Ok(v) => v,
            Err(e) => return errno_to_ret(e),
        };
        if cur_val != val {
            return errno_to_ret(EAGAIN);
        }
        let uaddr = arg1 as *mut u32;
        // SAFETY: `uaddr` is used only as an integer key and interrupts serialize `FUTEX_TABLE`.
        if unsafe { keira_ipc::futex::sys_futex(uaddr, futex_op, val, 0, core::ptr::null_mut(), 0) }
            .is_err()
        {
            return errno_to_ret(EINVAL);
        }
        // SAFETY: Syscall runs with interrupts masked so `CURRENT_TASK_IDX` is stable.
        let pid = unsafe { keira_task::scheduler::CURRENT_TASK_IDX };
        if pid > 0 && pid < keira_task::scheduler::MAX_TASKS {
            let should_block = {
                let _guard = keira_task::scheduler::SCHEDULER_LOCK.lock();
                // SAFETY: Caller holds `SCHEDULER_LOCK` while inspecting `FUTEX_TABLE`.
                if unsafe { keira_ipc::futex::is_futex_waiting(arg1 as usize, pid as u32) } {
                    // SAFETY: Caller holds `SCHEDULER_LOCK` and verified `0 < pid < MAX_TASKS`.
                    unsafe {
                        if let Some(ref mut t) = keira_task::scheduler::TASKS[pid] {
                            t.state = keira_task::types::TaskState::Blocked;
                            keira_task::scheduler::work_stealing::mark_task_dequeued(pid);
                        }
                    }
                    true
                } else {
                    false
                }
            };
            if should_block {
                #[cfg(not(test))]
                // SAFETY: `SCHEDULER_LOCK` is released and task is `Blocked` before enabling IRQs.
                unsafe {
                    core::arch::asm!("sti; int 32; cli");
                }
            }
            // SAFETY: Interrupts are masked after wakeup so `FUTEX_TABLE` access is exclusive.
            unsafe {
                keira_ipc::futex::cancel_futex_wait(arg1 as usize, pid as u32);
            }
        }
        return 0;
    }

    let uaddr = arg1 as *mut u32;
    // SAFETY: `uaddr` is used only as an integer key and interrupts serialize `FUTEX_TABLE`.
    match unsafe { keira_ipc::futex::sys_futex(uaddr, futex_op, val, 0, core::ptr::null_mut(), 0) }
    {
        Ok(ret) => ret as u64,
        Err(_) => errno_to_ret(EINVAL),
    }
}

/// Syscall 50: Create a file descriptor for event notification.
pub fn handle_eventfd(arg1: u64, arg2: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked so `EVENTFD_TABLE` access is exclusive.
    unsafe {
        keira_ipc::event::sys_eventfd(arg1 as u32, arg2 as u32).unwrap_or(errno_to_ret(ENOMEM))
    }
}

/// Syscall 51: Create a file descriptor for accepting signals.
pub fn handle_signalfd(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked so `EVENTFD_TABLE` access is exclusive.
    unsafe {
        keira_ipc::event::sys_signalfd(arg1 as i32, arg2, arg3 as u32)
            .unwrap_or(errno_to_ret(ENOMEM))
    }
}

/// Syscall 55: Open an epoll file descriptor.
pub fn handle_epoll_create(arg1: u64) -> u64 {
    keira_ipc::event::sys_epoll_create(arg1 as i32).unwrap_or(errno_to_ret(ENOMEM))
}

/// Syscall 56: Control interface for an epoll file descriptor.
pub fn handle_epoll_ctl(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    let op = (arg2 & 0xFFFF_FFFF) as i32;
    let fd = (arg2 >> 32) as i32;
    let event_ptr = arg3;
    let event = if op != keira_ipc::event::EPOLL_CTL_DEL {
        if event_ptr == 0 {
            return errno_to_ret(EFAULT);
        }
        if !event_ptr.is_multiple_of(core::mem::align_of::<keira_ipc::event::EpollEvent>() as u64) {
            return errno_to_ret(EINVAL);
        }
        // SAFETY: `event_ptr` is non-null and aligned; `copy_val_from_user` checks readable pages.
        match unsafe { copy_val_from_user::<keira_ipc::event::EpollEvent>(event_ptr) } {
            Ok(ev) => ev,
            Err(e) => return errno_to_ret(e),
        }
    } else if event_ptr != 0 {
        if !event_ptr.is_multiple_of(core::mem::align_of::<keira_ipc::event::EpollEvent>() as u64) {
            return errno_to_ret(EINVAL);
        }
        // SAFETY: `event_ptr` is non-null and aligned; `copy_val_from_user` checks readable pages.
        match unsafe { copy_val_from_user::<keira_ipc::event::EpollEvent>(event_ptr) } {
            Ok(ev) => ev,
            Err(e) => return errno_to_ret(e),
        }
    } else {
        keira_ipc::event::EpollEvent::default()
    };

    keira_ipc::event::epoll_ctl_internal(arg1 as i32, op, fd, event).unwrap_or(errno_to_ret(EINVAL))
}

/// Syscall 57: Wait for an I/O event on an epoll file descriptor.
pub fn handle_epoll_wait(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    let maxevents = (arg3 & 0xFFFF_FFFF) as i32;
    let timeout = (arg3 >> 32) as i32;
    if maxevents <= 0 || maxevents > 1024 {
        return errno_to_ret(EINVAL);
    }
    let events_out_ptr = arg2;
    if events_out_ptr == 0 {
        return errno_to_ret(EFAULT);
    }
    if !events_out_ptr.is_multiple_of(core::mem::align_of::<keira_ipc::event::EpollEvent>() as u64)
    {
        return errno_to_ret(EINVAL);
    }
    let size = (maxevents as usize) * core::mem::size_of::<keira_ipc::event::EpollEvent>();
    // SAFETY: `events_out_ptr` is non-null and aligned; `validate_user_ptr` checks writable pages.
    if let Err(e) = unsafe { validate_user_ptr(events_out_ptr, size as u64, true) } {
        return errno_to_ret(e);
    }

    let mut events_buf = [keira_ipc::event::EpollEvent::default(); 64];
    let cap = (maxevents as usize).min(events_buf.len());
    match keira_ipc::event::epoll_wait_buf(arg1 as i32, &mut events_buf[..cap], timeout) {
        Ok(count) => {
            if count > 0 {
                let byte_len = count * core::mem::size_of::<keira_ipc::event::EpollEvent>();
                // SAFETY: `count <= cap <= events_buf.len()` so `src_bytes` reads valid slots.
                let src_bytes = unsafe {
                    core::slice::from_raw_parts(events_buf.as_ptr() as *const u8, byte_len)
                };
                // SAFETY: `events_out_ptr` was validated writable and `src_bytes` has `byte_len` B.
                if unsafe { crate::user_copy::copy_to_user(events_out_ptr, src_bytes) }.is_err() {
                    return errno_to_ret(EFAULT);
                }
            }
            count as u64
        }
        Err(_) => errno_to_ret(EINVAL),
    }
}

/// Syscall 58: Open a message queue.
pub fn handle_mq_open(arg1: u64, arg2: u64) -> u64 {
    let name_ptr = arg1 as *const u8;
    if name_ptr.is_null() {
        return errno_to_ret(EFAULT);
    }
    let mut name_buf = [0u8; 32];
    // SAFETY: `read_user_string` checks null, user bounds and page mappings into `name_buf`.
    let len = match unsafe { read_user_string(name_ptr, &mut name_buf) } {
        Ok(l) => l,
        Err(e) => return errno_to_ret(e),
    };
    if let Ok(name_str) = core::str::from_utf8(&name_buf[..len]) {
        // SAFETY: `name_str` is valid UTF-8 and interrupts are masked for `MQUEUE_TABLE`.
        match unsafe {
            keira_ipc::mqueue::mq_open(
                name_str,
                arg2 as u32,
                keira_ipc::mqueue::MQUEUE_MAX_MSGS,
                keira_ipc::mqueue::MQUEUE_MSG_SIZE,
            )
        } {
            Ok(mqid) => mqid as u64,
            Err(_) => errno_to_ret(ENOMEM),
        }
    } else {
        errno_to_ret(EINVAL)
    }
}

/// Syscall 75: Posix shared memory semaphores.
pub fn handle_shm_sem(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    // SAFETY: Syscall runs with interrupts masked so `SHM_TABLE` and `SEM_TABLE` are exclusive.
    unsafe { keira_ipc::shm::sys_shm_sem(arg1 as u32, arg2, arg3).unwrap_or(errno_to_ret(EINVAL)) }
}
