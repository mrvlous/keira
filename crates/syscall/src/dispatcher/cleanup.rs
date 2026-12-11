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

//! Process lifecycle cleanup hooks and resource reclamation.

/// Kernel-wide resource cleanup hook for exiting or reaped processes.
/// Automatically closes orphaned sockets and purges stale futex wait slots.
pub fn syscall_task_cleanup_hook(pid: usize) {
    // SAFETY: Callers hold `SCHEDULER_LOCK` or `TASKS` exclusivity with valid `pid < MAX_TASKS`.
    unsafe {
        if let Some(ref mut task) = keira_task::scheduler::TASKS[pid] {
            if task.clear_child_tid != 0 {
                let ctid = task.clear_child_tid;
                task.clear_child_tid = 0;
                if pid == keira_task::scheduler::CURRENT_TASK_IDX
                    && task.pml4_phys == keira_mem::vmm::active_pml4()
                {
                    let zero: u32 = 0;
                    let _ = crate::user_copy::copy_to_user(ctid, &zero.to_ne_bytes());
                }
                let _ = crate::dispatcher::handlers::ipc::wake_futex_tasks_locked(ctid as usize, 1);
            }
            for fd_entry in &task.fds {
                if fd_entry.is_open {
                    if fd_entry.is_socket {
                        let _ = keira_net::socket::close_socket(fd_entry.socket_id as u64);
                    } else if fd_entry.is_pipe {
                        if fd_entry.pipe_write {
                            keira_ipc::pipe::close_pipe_write(fd_entry.pipe_id);
                        } else {
                            keira_ipc::pipe::close_pipe_read(fd_entry.pipe_id);
                        }
                    }
                }
            }
        }
        keira_ipc::cleanup_futex_waiters_for_pid(pid as u32);
        keira_ipc::uring::cleanup_rings_for_pid(pid);
        keira_ipc::event::cleanup_epoll_for_pid(pid);
    }
}
