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

//! Process management, preemptive multitasking scheduler, cgroups, MAC policies and signal delivery.

#![no_std]
#![allow(static_mut_refs)]

pub mod aslr;
pub mod cgroups;
pub mod rlimit;
pub mod scheduler;
pub mod security;
pub mod signal;
pub mod stack;
pub mod types;
pub mod wait;
pub mod workqueue;

pub use aslr::{
    generate_task_aslr_offsets, get_aslr_limits, get_aslr_policy, get_aslr_status, set_aslr_policy,
    AslrStatus, ASLR_MODE_CONSERVATIVE, ASLR_MODE_DISABLED, ASLR_MODE_FULL,
};
pub use cgroups::{
    account_task_cpu_tick, attach_task_to_cgroup, cgroup_cpu_allowed, charge_cgroup_cpu_tick,
    charge_cgroup_memory, charge_current_task_memory, charge_task_memory, check_memory_limit,
    create_cgroup, delete_cgroup, format_proc_cgroups, get_cgroup_stats, get_cgroup_table,
    init as cgroups_init, refill_cgroup_credits, release_cgroup_memory,
    release_current_task_memory, release_task_cgroup_accounting, reset_cgroup_accounting,
    set_cgroup_limits, translate_pid_to_namespace, Cgroup, MAX_CGROUPS, MAX_CPU_CREDIT,
};
pub use rlimit::{
    default_rlimits, format_task_limits, resource_name, resource_unit, RLimit, RLIMIT_AS,
    RLIMIT_CORE, RLIMIT_CPU, RLIMIT_DATA, RLIMIT_FSIZE, RLIMIT_LOCKS, RLIMIT_MEMLOCK,
    RLIMIT_MSGQUEUE, RLIMIT_NICE, RLIMIT_NOFILE, RLIMIT_NPROC, RLIMIT_RSS, RLIMIT_RTPRIO,
    RLIMIT_RTTIME, RLIMIT_SIGPENDING, RLIMIT_STACK, RLIM_INFINITY, RLIM_NLIMITS,
};
#[cfg(target_arch = "x86")]
pub use scheduler::cleanup_user_tasks_except0;
pub use scheduler::{
    clone_current_task, enqueue_task, exit_current, fork_current_task, get_current_egid,
    get_current_euid, get_current_gid, get_current_pending_signals, get_current_pgid,
    get_current_sid, get_current_signal_mask, get_current_uid, get_task_pgid, get_task_sid,
    init as scheduler_init, is_task_queued, is_task_ready, kworker_daemon, list_tasks,
    mark_task_dequeued, pick_next_task, pop_local, push_local, reap_orphaned_zombies,
    register_task_cleanup_hook, runqueue_len, schedule_tick, scheduler_get_stats, send_signal,
    set_current_gid, set_current_uid, set_saved_sigcontext, set_task_pgid, setsid_current, spawn,
    spawn_user, steal_from, stop_task, sys_sigprocmask, sys_waitpid, take_saved_sigcontext,
    wait_for_task, ChaseLevDeque, TaskResourceCleanupHook, CLONE_CHILD_CLEARTID,
    CLONE_CHILD_SETTID, CLONE_FILES, CLONE_FS, CLONE_PARENT_SETTID, CLONE_SETTLS, CLONE_SIGHAND,
    CLONE_THREAD, CLONE_VM, CPU_RUNQUEUES, CURRENT_TASK_IDX, ERR_RLIMIT_NPROC, MAX_CPU_CORES,
    MAX_TASKS, SCHEDULER_INITIALIZED, SIG_BLOCK, SIG_SETMASK, SIG_UNBLOCK, TASKS, TASK_QUEUED,
    TASK_STACK_PAGES, TASK_STACK_SIZE,
};
pub use security as seccomp;
pub use security::{
    check_path_access, check_syscall, get_mac_mode, get_mac_rules, get_mac_stats, get_seccomp_mode,
    get_seccomp_stats, seccomp_allow_syscall, seccomp_deny_syscall, seccomp_is_syscall_allowed,
    seccomp_reset, set_mac_mode, set_seccomp_mode, sys_seccomp, MacAuditEvent, MacDomain, MacMode,
    MacRule, SeccompMode, SeccompState, MAC_APPEND, MAC_ENABLED, MAC_EXEC, MAC_READ, MAC_WRITE,
    SECCOMP_SET_MODE_FILTER, SECCOMP_SET_MODE_STRICT,
};
pub use signal::{
    add_job, reset_signal_handlers, sys_kill, JobInfo, JobState, JOB_COUNT, JOB_TABLE, MAX_JOBS,
    SIGABRT, SIGALRM, SIGBUS, SIGCHLD, SIGCONT, SIGFPE, SIGHUP, SIGILL, SIGINT, SIGKILL, SIGPIPE,
    SIGQUIT, SIGSEGV, SIGSTOP, SIGTERM, SIGTRAP, SIGUSR1, SIGUSR2,
};
pub use stack::*;
pub use types::{FileDescriptor, InterruptContext, Task, TaskState, MAX_FDS};
pub use wait::{
    format_waitqueue_stats, get_wait_queue_snapshots, WaitQueueEntry, WaitQueueHead,
    WaitQueueSnapshot, CHILD_EXIT_WQ, KFLUSHD_WQ, KSWAPD_WQ, MAX_WAITERS_PER_QUEUE, PIPE_READ_WQ,
    PIPE_WRITE_WQ, REGISTERED_WAIT_QUEUES, WORKQUEUE_WQ, WQ_FLAG_EXCLUSIVE, WQ_FLAG_WOKEN,
};
pub use workqueue::{
    cancel_system_work, flush_system_workqueues, format_workqueue_stats, get_workqueue_snapshots,
    process_pending_workqueues, run_workqueue_self_test, schedule_delayed_work, schedule_work,
    DelayedWork, WorkFn, WorkItemSnapshot, WorkQueueSnapshot, WorkQueueStruct,
    MAX_WORK_ITEMS_PER_QUEUE, REGISTERED_WORKQUEUES, SYSTEM_UNBOUND_WQ, SYSTEM_WQ,
    WORK_STRUCT_ACTIVE, WORK_STRUCT_COMPLETED, WORK_STRUCT_DELAYED, WORK_STRUCT_PENDING,
};

#[cfg(test)]
mod tests;
