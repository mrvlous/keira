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

//! Unit tests for scheduler state, process credentials, signal masks and zombie reaping.

use super::*;
use crate::signal::constants::SIG_BLOCK;
use crate::types::{FileDescriptor, InterruptContext, Task, TaskState, MAX_FDS};
use ::core::sync::atomic::{AtomicBool, Ordering};

static TEST_MUTEX: AtomicBool = AtomicBool::new(false);

struct TestLock;

impl TestLock {
    fn acquire() -> Self {
        while TEST_MUTEX
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            ::core::hint::spin_loop();
        }
        TestLock
    }
}

impl Drop for TestLock {
    fn drop(&mut self) {
        TEST_MUTEX.store(false, Ordering::Release);
    }
}

#[test]
fn test_seccomp_syscall_activation_and_monotonic_mode() {
    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes scheduler global access and `init()` installs a clean current task.
    unsafe {
        init();
        assert_eq!(
            crate::security::get_seccomp_mode(),
            crate::security::SeccompMode::Disabled
        );
        assert!(crate::security::sys_seccomp(99, 0, 0).is_err());
        assert!(
            crate::security::sys_seccomp(crate::security::SECCOMP_SET_MODE_STRICT, 1, 0).is_err()
        );

        assert!(
            crate::security::sys_seccomp(crate::security::SECCOMP_SET_MODE_FILTER, 0, 0).is_ok()
        );
        assert_eq!(
            crate::security::get_seccomp_mode(),
            crate::security::SeccompMode::Filter
        );
        assert!(
            crate::security::sys_seccomp(crate::security::SECCOMP_SET_MODE_STRICT, 0, 0).is_err()
        );
        assert!(
            crate::security::sys_seccomp(crate::security::SECCOMP_SET_MODE_FILTER, 0, 0).is_ok()
        );
        assert_eq!(
            crate::security::get_seccomp_mode(),
            crate::security::SeccompMode::Filter
        );
    }
}

#[test]
fn test_task_credentials_and_sigcontext() {
    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes scheduler global access and `init()` sets `CURRENT_TASK_IDX = 0` with `TASKS[0]` valid.
    unsafe {
        init();
        assert_eq!(get_current_uid(), 0);
        assert_eq!(get_current_euid(), 0);
        assert_eq!(get_current_gid(), 0);
        assert_eq!(get_current_egid(), 0);

        // Privileged (root) changes to UID 1000
        assert!(set_current_uid(1000).is_ok());
        assert_eq!(get_current_uid(), 1000);
        assert_eq!(get_current_euid(), 1000);

        // Non-root cannot escalate back to 0
        assert!(set_current_uid(0).is_err());
        assert_eq!(get_current_uid(), 1000);

        // Sigcontext save and take lifecycle
        assert!(take_saved_sigcontext().is_none());
        let ctx = InterruptContext {
            rip: 0x40001000,
            rax: 42,
            ..Default::default()
        };
        set_saved_sigcontext(ctx);
        let restored = take_saved_sigcontext().expect("Saved context should exist");
        let rip = restored.rip;
        let rax = restored.rax;
        assert_eq!(rip, 0x40001000);
        assert_eq!(rax, 42);
        assert!(take_saved_sigcontext().is_none());
    }
}

#[test]
fn test_task_process_groups_and_sessions() {
    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes scheduler globals while this test initializes and cleans up `TASKS[1]` and `CURRENT_TASK_IDX`.
    unsafe {
        init();
        assert_eq!(get_current_pgid(), 0);
        assert_eq!(get_current_sid(), 0);
        assert_eq!(get_task_pgid(0), Ok(0));
        assert_eq!(get_task_sid(0), Ok(0));

        // Process 0 is session leader (sid == 0, id == 0), cannot change pgid to 10
        assert!(set_task_pgid(0, 10).is_err());
        assert_eq!(get_current_pgid(), 0);

        // Setting pgid to own PID (0) succeeds
        assert!(set_task_pgid(0, 0).is_ok());
        assert_eq!(get_current_pgid(), 0);

        // Process group leader cannot call setsid
        assert!(setsid_current().is_err());

        // Create child process 1 in session 0
        let child_task = Task {
            id: 1,
            name: "child_proc",
            comm: [0u8; 32],
            comm_len: 0,
            cmdline: [0u8; 128],
            cmdline_len: 0,
            rsp: 0,
            stack_addr: 0,
            state: TaskState::Ready,
            fds: [FileDescriptor::new(); MAX_FDS],
            program_break: 0,
            program_break_start: 0,
            cwd: [0u8; 128],
            cwd_len: 1,
            parent_id: 0,
            pml4_phys: 0,
            exit_code: 0,
            is_user: true,
            uid: 0,
            gid: 0,
            euid: 0,
            egid: 0,
            saved_sigcontext: None,
            signal_mask: 0,
            pending_signals: 0,
            is_orphan: false,
            tgid: 1,
            is_thread: false,
            clear_child_tid: 0,
            tls: 0,
            cpu_ticks: 0,
            switches: 0,
            stack_aslr_offset: 0,
            mmap_aslr_offset: 0,
            brk_aslr_offset: 0,
            rlimits: crate::rlimit::default_rlimits(),
            seccomp: crate::security::seccomp::SeccompState::disabled(),
            pgid: 0,
            sid: 0,
            on_cpu: false,
            cgroup_id: 0,
            cgroup_charged_bytes: 0,
            mem_slot: 0,
            mem_owner: false,
        };
        TASKS[1] = Some(child_task);

        // Parent (0) can set child (1) to be process group leader of PGID 1
        assert!(set_task_pgid(1, 1).is_ok());
        assert_eq!(get_task_pgid(1), Ok(1));

        // Parent can change child's PGID to 10
        assert!(set_task_pgid(1, 10).is_ok());
        assert_eq!(get_task_pgid(1), Ok(10));

        // Passing 0 sets PGID to child's own PID (1)
        assert!(set_task_pgid(1, 0).is_ok());
        assert_eq!(get_task_pgid(1), Ok(1));

        // When child is current task and not group leader, setsid succeeds
        CURRENT_TASK_IDX = 1;
        assert!(set_task_pgid(1, 0).is_ok()); // pgid is 1 (group leader)
        assert!(setsid_current().is_err()); // group leader cannot setsid

        // Set child pgid to 0 (inherited from parent), then setsid succeeds
        if let Some(ref mut t) = TASKS[1] {
            t.pgid = 0;
        }
        let new_sid = setsid_current().expect("setsid should succeed");
        assert_eq!(new_sid, 1);
        assert_eq!(get_current_pgid(), 1);
        assert_eq!(get_current_sid(), 1);

        // Reset CURRENT_TASK_IDX back to 0 and clean up slot 1
        CURRENT_TASK_IDX = 0;
        TASKS[1] = None;
    }
}

#[test]
fn test_signal_masking_and_pending_signals() {
    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes scheduler globals and `old_set` is a valid aligned stack `u32` (with null passed for `SIG_UNBLOCK`).
    unsafe {
        init();

        assert_eq!(get_current_signal_mask(), 0);
        assert_eq!(get_current_pending_signals(), 0);

        let set = 1 << 10;
        let mut old_set = 0u32;
        assert!(sys_sigprocmask(SIG_BLOCK, set, &mut old_set).is_ok());
        assert_eq!(old_set, 0);
        assert_eq!(get_current_signal_mask(), 1 << 10);

        let mut kill_old = 0u32;
        assert!(sys_sigprocmask(SIG_BLOCK, 1 << 9, &mut kill_old).is_ok());
        assert_eq!(get_current_signal_mask() & (1 << 9), 0);

        assert!(send_signal(0, 10).is_ok());
        assert_ne!(get_current_pending_signals() & (1 << 10), 0);

        assert!(sys_sigprocmask(SIG_UNBLOCK, 1 << 10, ::core::ptr::null_mut()).is_ok());
        assert_eq!(get_current_signal_mask() & (1 << 10), 0);
        assert_eq!(get_current_pending_signals() & (1 << 10), 0);
    }
}

#[test]
fn test_orphan_reparenting_and_reap() {
    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes scheduler globals and `TASKS[1]` is a dummy zombie task with no active CPU stack or page table.
    unsafe {
        init();
        let cur_idx = ::core::ptr::read_volatile(&raw const CURRENT_TASK_IDX);
        assert_eq!(cur_idx, 0);
        assert!(TASKS[0].is_some());

        // Create a dummy zombie child orphaned to PID 0
        let dummy_task = Task {
            id: 1,
            name: "dummy_orphan",
            comm: [0u8; 32],
            comm_len: 0,
            cmdline: [0u8; 128],
            cmdline_len: 0,
            rsp: 0,
            stack_addr: 0,
            state: TaskState::Zombie(42),
            fds: [FileDescriptor::new(); MAX_FDS],
            program_break: 0,
            program_break_start: 0,
            cwd: [0u8; 128],
            cwd_len: 1,
            parent_id: 0,
            pml4_phys: 0,
            exit_code: 42,
            is_user: false,
            uid: 0,
            gid: 0,
            euid: 0,
            egid: 0,
            saved_sigcontext: None,
            signal_mask: 0,
            pending_signals: 0,
            is_orphan: true,
            tgid: 1,
            is_thread: false,
            clear_child_tid: 0,
            tls: 0,
            cpu_ticks: 0,
            switches: 0,
            stack_aslr_offset: 0,
            mmap_aslr_offset: 0,
            brk_aslr_offset: 0,
            rlimits: crate::rlimit::default_rlimits(),
            seccomp: crate::security::seccomp::SeccompState::disabled(),
            pgid: 1,
            sid: 1,
            on_cpu: false,
            cgroup_id: 0,
            cgroup_charged_bytes: 0,
            mem_slot: 0,
            mem_owner: false,
        };
        TASKS[1] = Some(dummy_task);
        assert!(TASKS[1].is_some());

        // Reaping orphaned zombies should find and free slot 1
        reap_orphaned_zombies();
        assert!(TASKS[1].is_none());
    }
}

#[test]
fn test_rlimit_nproc_blocks_process_creation() {
    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes scheduler globals; only `TASKS` metadata is inspected and no user
    // stack or page table is touched because both spawn paths reject before allocation.
    unsafe {
        init();
        let mut user_task = Task {
            id: 1,
            name: "nproc_user",
            comm: [0u8; 32],
            comm_len: 0,
            cmdline: [0u8; 128],
            cmdline_len: 0,
            rsp: 0,
            stack_addr: 0,
            state: TaskState::Ready,
            fds: [FileDescriptor::new(); MAX_FDS],
            program_break: 0,
            program_break_start: 0,
            cwd: [0u8; 128],
            cwd_len: 1,
            parent_id: 0,
            pml4_phys: 0,
            exit_code: 0,
            is_user: true,
            uid: 500,
            gid: 500,
            euid: 500,
            egid: 500,
            saved_sigcontext: None,
            signal_mask: 0,
            pending_signals: 0,
            is_orphan: false,
            tgid: 1,
            is_thread: false,
            clear_child_tid: 0,
            tls: 0,
            cpu_ticks: 0,
            switches: 0,
            stack_aslr_offset: 0,
            mmap_aslr_offset: 0,
            brk_aslr_offset: 0,
            rlimits: crate::rlimit::default_rlimits(),
            seccomp: crate::security::seccomp::SeccompState::disabled(),
            pgid: 0,
            sid: 0,
            on_cpu: false,
            cgroup_id: 0,
            cgroup_charged_bytes: 0,
            mem_slot: 0,
            mem_owner: false,
        };
        user_task.rlimits[crate::rlimit::RLIMIT_NPROC] = crate::rlimit::RLimit::new(1, 1);
        TASKS[1] = Some(user_task);

        let saved_cwd = TASKS[0].as_ref().unwrap().cwd;
        let saved_cwd_len = TASKS[0].as_ref().unwrap().cwd_len;
        if let Some(ref mut parent) = TASKS[0] {
            parent.is_user = true;
            parent.uid = 500;
            parent.rlimits[crate::rlimit::RLIMIT_NPROC] = crate::rlimit::RLimit::new(1, 1);
        }

        assert_eq!(
            crate::scheduler::process::user_task_count(500),
            2,
            "both current and dummy tasks must count toward RLIMIT_NPROC"
        );
        assert_eq!(
            spawn_user("blocked", 0, 0, 0),
            Err(crate::scheduler::ERR_RLIMIT_NPROC)
        );
        assert_eq!(fork_current_task(), Err(crate::scheduler::ERR_RLIMIT_NPROC));

        TASKS[1] = None;
        if let Some(ref mut parent) = TASKS[0] {
            parent.is_user = false;
            parent.uid = 0;
            parent.rlimits[crate::rlimit::RLIMIT_NPROC] =
                crate::rlimit::default_rlimits()[crate::rlimit::RLIMIT_NPROC];
            parent.cwd = saved_cwd;
            parent.cwd_len = saved_cwd_len;
        }
    }
}

#[test]
fn test_scheduler_telemetry_counters() {
    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes access to scheduler globals while `init()` resets the task table.
    unsafe {
        init();
    }
    let (switches, ticks, active) = scheduler_get_stats();
    let _ = switches;
    let _ = ticks;
    assert!(active >= 1, "At least task 0 must be active in scheduler");
}

#[test]
fn test_clone_constants_and_thread_semantics() {
    use crate::scheduler::process::clone::*;
    assert_eq!(CLONE_VM, 0x0000_0100);
    assert_eq!(CLONE_FS, 0x0000_0200);
    assert_eq!(CLONE_FILES, 0x0000_0400);
    assert_eq!(CLONE_SIGHAND, 0x0000_0800);
    assert_eq!(CLONE_THREAD, 0x0001_0000);
    assert_eq!(CLONE_SETTLS, 0x0008_0000);
    assert_eq!(CLONE_PARENT_SETTID, 0x0010_0000);
    assert_eq!(CLONE_CHILD_CLEARTID, 0x0020_0000);
    assert_eq!(CLONE_CHILD_SETTID, 0x0100_0000);

    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes scheduler globals while `init()` resets `TASKS[0]` for inspection.
    unsafe {
        init();
        if let Some(ref t) = TASKS[0] {
            assert_eq!(t.tgid, 0);
            assert!(!t.is_thread);
            assert_eq!(t.clear_child_tid, 0);
            assert_eq!(t.tls, 0);
        }
    }
}

#[test]
fn test_kthread_lifecycle_and_daemons() {
    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes scheduler globals while `init()` and `kthread_create()` populate `TASKS`.
    unsafe {
        init();
        assert!(TASKS[0].is_some());
        assert_eq!(TASKS[0].as_ref().unwrap().name, "kernel_shell");

        // Verify standard kernel daemons spawned by init_kthreads
        assert!(TASKS[1].is_some());
        assert_eq!(TASKS[1].as_ref().unwrap().name, "kthreadd");
        assert!(!TASKS[1].as_ref().unwrap().is_user);
        assert_eq!(TASKS[1].as_ref().unwrap().parent_id, 0);

        assert!(TASKS[2].is_some());
        assert_eq!(TASKS[2].as_ref().unwrap().name, "kswapd0");
        assert!(!TASKS[2].as_ref().unwrap().is_user);

        assert!(TASKS[3].is_some());
        assert_eq!(TASKS[3].as_ref().unwrap().name, "kflushd");
        assert!(!TASKS[3].as_ref().unwrap().is_user);

        assert!(TASKS[4].is_some());
        assert_eq!(TASKS[4].as_ref().unwrap().name, "kworker/0:0");
        assert!(!TASKS[4].as_ref().unwrap().is_user);
        assert_eq!(TASKS[4].as_ref().unwrap().parent_id, 1);

        // Test spawning a dynamic custom kernel thread
        let custom_pid = kthread_create("kworker_test", kthreadd_daemon).expect("spawn kthread");
        assert_eq!(custom_pid, 5);
        let task = TASKS[custom_pid].as_ref().unwrap();
        assert_eq!(task.name, "kworker_test");
        assert!(!task.is_user);
        assert_eq!(task.state, TaskState::Ready);
    }
}

#[test]
fn test_exit_current_invokes_cleanup_before_clearing_fds() {
    use ::core::sync::atomic::{AtomicBool, Ordering};
    static HOOK_SAW_OPEN_SOCKET: AtomicBool = AtomicBool::new(false);

    fn verify_cleanup_hook(pid: usize) {
        // SAFETY: Invoked synchronously by `exit_current` while `_lock` serializes access to `TASKS[pid]`.
        unsafe {
            if let Some(ref task) = TASKS[pid] {
                if task.fds[3].is_open && task.fds[3].is_socket {
                    HOOK_SAW_OPEN_SOCKET.store(true, Ordering::SeqCst);
                }
            }
        }
    }

    let _lock = TestLock::acquire();
    // SAFETY: `_lock` serializes scheduler globals while `exit_current` runs on the spawned test task and restores `CURRENT_TASK_IDX`.
    unsafe {
        init();
        let pid = spawn("exit_cleanup_test", kthreadd_daemon).expect("spawn test task");
        if let Some(ref mut t) = TASKS[pid] {
            t.fds[3] = FileDescriptor::new_socket(77, false);
        }
        HOOK_SAW_OPEN_SOCKET.store(false, Ordering::SeqCst);
        register_task_cleanup_hook(verify_cleanup_hook);

        let saved_curr = CURRENT_TASK_IDX;
        CURRENT_TASK_IDX = pid;
        exit_current(0);
        CURRENT_TASK_IDX = saved_curr;

        assert!(
            HOOK_SAW_OPEN_SOCKET.load(Ordering::SeqCst),
            "TASK_CLEANUP_HOOK must inspect open FDs before exit_current clears them"
        );
        assert!(!TASKS[pid].as_ref().unwrap().fds[3].is_open);
        TASKS[pid] = None;
    }
}
