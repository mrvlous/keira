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

//! Kernel thread (kthread) lifecycle, worker daemons and Ring 0 execution.

pub mod daemon {
    use crate::scheduler::core::TASKS;
    use crate::scheduler::process::spawn;
    use crate::types::TaskState;

    /// Blocks the current kthread on `wq` until explicitly awakened by a producer.
    ///
    /// # Safety
    /// Caller guarantees `wq` points to a static or valid `WaitQueueHead` and `CURRENT_TASK_IDX` is valid.
    #[cfg(target_os = "none")]
    unsafe fn wait_on_kthread_wq(wq: *mut crate::wait::WaitQueueHead) {
        let pid = crate::scheduler::core::CURRENT_TASK_IDX;
        let queue = &mut *wq;
        queue.prepare_to_wait(crate::wait::WaitQueueEntry::new(pid, 0), TaskState::Blocked);
        core::arch::asm!("sti; int 32");
        queue.finish_wait(pid);
    }

    /// Marks the current kthread blocked and triggers an interrupt yield to the scheduler.
    ///
    /// # Safety
    /// Caller must run from a schedulable kthread context with interrupts enabled during `int 32`.
    #[cfg(target_os = "none")]
    unsafe fn sleep_kthread_idle() {
        let pid = crate::scheduler::core::CURRENT_TASK_IDX;
        if let Some(ref mut t) = TASKS[pid] {
            t.state = TaskState::Blocked;
        }
        crate::scheduler::work_stealing::mark_task_dequeued(pid);
        core::arch::asm!("sti; int 32");
    }

    /// Master kernel daemon worker function.
    pub fn kthreadd_daemon() {
        loop {
            #[cfg(target_os = "none")]
            // SAFETY: Executes in Ring 0 kthread context with a valid
            // `CURRENT_TASK_IDX` so `sleep_kthread_idle` can yield via `int 32`.
            unsafe {
                sleep_kthread_idle();
            }
            #[cfg(not(target_os = "none"))]
            core::hint::spin_loop();
        }
    }

    /// Background page reclamation and slab monitor daemon.
    pub fn kswapd_daemon() {
        loop {
            // SAFETY: Single `kswapd0` daemon serializes `kswapd_step` calls and
            // `evict_clean_pages` acquires `PAGE_CACHE_LOCK` for each budget.
            unsafe {
                let _reclaimed =
                    keira_mem::vmm::kswapd_step(Some(keira_fs::cache::evict_clean_pages));
            }
            #[cfg(target_os = "none")]
            // SAFETY: Runs in Ring 0 `kswapd0` kthread context where `KSWAPD_WQ` is a
            // valid static wait queue and `CURRENT_TASK_IDX` identifies `kswapd0`.
            unsafe {
                if !keira_mem::is_any_zone_under_pressure() {
                    wait_on_kthread_wq(core::ptr::addr_of_mut!(crate::wait::KSWAPD_WQ));
                } else {
                    core::arch::asm!("pause");
                }
            }
            #[cfg(not(target_os = "none"))]
            core::hint::spin_loop();
        }
    }

    /// Background buffer and page cache writeback daemon.
    pub fn kflushd_daemon() {
        loop {
            // SAFETY: Single `kflushd` daemon serializes `kflushd_step` writeback
            // sweeps over global page cache telemetry.
            unsafe {
                let _flushed = keira_fs::cache::kflushd_step();
            }
            #[cfg(target_os = "none")]
            // SAFETY: Runs in Ring 0 `kflushd` kthread context where `KFLUSHD_WQ` is a
            // valid static wait queue and `CURRENT_TASK_IDX` identifies `kflushd`.
            unsafe {
                wait_on_kthread_wq(core::ptr::addr_of_mut!(crate::wait::KFLUSHD_WQ));
            }
            #[cfg(not(target_os = "none"))]
            core::hint::spin_loop();
        }
    }

    /// Background kernel workqueue executor daemon (`[kworker/0:0]`).
    pub fn kworker_daemon() {
        loop {
            let _processed = crate::workqueue::process_pending_workqueues();
            #[cfg(target_os = "none")]
            // SAFETY: Runs in Ring 0 `kworker/0:0` kthread; `SYSTEM_WQ`,
            // `SYSTEM_UNBOUND_WQ` and `WORKQUEUE_WQ` are valid static instances.
            unsafe {
                let has_pending = !(&*core::ptr::addr_of!(crate::workqueue::SYSTEM_WQ)).is_empty()
                    || !(&*core::ptr::addr_of!(crate::workqueue::SYSTEM_UNBOUND_WQ)).is_empty();
                if !has_pending {
                    wait_on_kthread_wq(core::ptr::addr_of_mut!(crate::wait::WORKQUEUE_WQ));
                } else {
                    core::arch::asm!("pause");
                }
            }
            #[cfg(not(target_os = "none"))]
            core::hint::spin_loop();
        }
    }

    /// Spawns a named kernel thread running strictly in Ring 0.
    pub fn kthread_create(name: &'static str, entry: fn()) -> Result<usize, &'static str> {
        // SAFETY: Called during boot/single-core init with `SCHEDULER_LOCK` unheld,
        // `CURRENT_TASK_IDX < MAX_TASKS`, initialized PMM/VMM and a valid `entry`.
        unsafe { spawn(name, entry) }
    }

    /// Initializes canonical Linux-grade background kernel daemons.
    pub fn init_kthreads() {
        // Spawn kthreadd (PID 1)
        if let Ok(pid) = kthread_create("kthreadd", kthreadd_daemon) {
            // SAFETY: `pid` is a valid slot returned by `kthread_create` during
            // single-core boot initialization with no concurrent `TASKS` accesses.
            unsafe {
                if let Some(ref mut t) = TASKS[pid] {
                    t.state = TaskState::Blocked;
                    t.parent_id = 0;
                }
            }
        }
        // Spawn kswapd0 (PID 2)
        if let Ok(pid) = kthread_create("kswapd0", kswapd_daemon) {
            // SAFETY: `pid` is a valid slot from `kthread_create` during boot init with
            // exclusive access to `TASKS[pid]` and `KSWAPD_WQ`.
            unsafe {
                if let Some(ref mut t) = TASKS[pid] {
                    t.state = TaskState::Blocked;
                    t.parent_id = 1;
                }
                crate::wait::KSWAPD_WQ
                    .prepare_to_wait(crate::wait::WaitQueueEntry::new(pid, 0), TaskState::Blocked);
            }
        }
        // Spawn kflushd (PID 3)
        if let Ok(pid) = kthread_create("kflushd", kflushd_daemon) {
            // SAFETY: `pid` is a valid slot from `kthread_create` during boot init with
            // exclusive access to `TASKS[pid]` and `KFLUSHD_WQ`.
            unsafe {
                if let Some(ref mut t) = TASKS[pid] {
                    t.state = TaskState::Blocked;
                    t.parent_id = 1;
                }
                crate::wait::KFLUSHD_WQ
                    .prepare_to_wait(crate::wait::WaitQueueEntry::new(pid, 0), TaskState::Blocked);
            }
        }
        // Spawn kworker/0:0 (PID 4)
        if let Ok(pid) = kthread_create("kworker/0:0", kworker_daemon) {
            // SAFETY: `pid` is a valid slot from `kthread_create` during boot init with
            // exclusive access to `TASKS[pid]` and `WORKQUEUE_WQ`.
            unsafe {
                if let Some(ref mut t) = TASKS[pid] {
                    t.state = TaskState::Blocked;
                    t.parent_id = 1;
                }
                (&mut *core::ptr::addr_of_mut!(crate::wait::WORKQUEUE_WQ))
                    .prepare_to_wait(crate::wait::WaitQueueEntry::new(pid, 0), TaskState::Blocked);
            }
        }
    }
}

pub use self::daemon::{
    init_kthreads, kflushd_daemon, kswapd_daemon, kthread_create, kthreadd_daemon, kworker_daemon,
};
