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

//! Unit tests for control group allocation, limits and deletion.

use super::*;

#[test]
fn test_cgroups_quota_and_slice_lifecycle() {
    // SAFETY: `CGROUP_TABLE` and `NEXT_CGROUP_ID` are accessed exclusively in this single-threaded test with no overlapping slice borrows.
    unsafe {
        let (active0, used0, max0) = get_cgroup_stats();
        assert!(active0 >= 3);
        let _ = (used0, max0);

        let table = get_cgroup_table();
        assert_eq!(table[0].name_str(), "root");
        assert_eq!(table[1].name_str(), "system.slice");
        assert_eq!(table[2].name_str(), "user.slice");

        // Create custom test cgroup
        let new_id =
            create_cgroup("test.slice", 8 * 1024 * 1024, 256).expect("Create cgroup failed");
        assert!(new_id >= 3);

        // Update limits
        set_cgroup_limits("test.slice", Some(12 * 1024 * 1024), Some(300))
            .expect("Set limits failed");

        let updated_table = get_cgroup_table();
        let found = updated_table
            .iter()
            .find(|cg| cg.in_use && cg.id == new_id)
            .expect("Target cgroup not found");
        assert_eq!(found.max_memory_bytes, 12 * 1024 * 1024);
        assert_eq!(found.max_cpu_shares, 300);

        // Cannot delete root
        assert!(delete_cgroup("root").is_err());

        // Delete custom cgroup
        delete_cgroup("test.slice").expect("Delete failed");
    }
}

#[test]
fn test_cgroup_memory_charging_and_cpu_gate() {
    // SAFETY: Single-threaded test owns CGROUP_TABLE and TASKS without live slice aliases.
    unsafe {
        let cid = create_cgroup("acct.slice", 8192, 64).expect("create accounting cgroup");
        assert!(charge_cgroup_memory(cid, 4096).is_ok());
        assert!(charge_cgroup_memory(cid, 8192).is_err());
        release_cgroup_memory(cid, 4096);
        assert!(cgroup_cpu_allowed(cid));
        set_cgroup_limits("acct.slice", None, Some(0)).expect("set zero shares");
        assert!(!cgroup_cpu_allowed(cid));
        set_cgroup_limits("acct.slice", None, Some(64)).expect("restore shares");
        assert!(cgroup_cpu_allowed(cid));
        delete_cgroup("acct.slice").expect("delete accounting cgroup");
    }
}

#[test]
fn test_cgroup_weighted_cpu_credit_scheduling() {
    // SAFETY: Single-threaded test owns CGROUP_TABLE and TASKS slots 60/61 and restores state.
    unsafe {
        assert!(set_cgroup_limits("root", None, Some(1024)).is_ok());
        assert!(set_cgroup_limits("system.slice", None, Some(256)).is_ok());
        assert!(set_cgroup_limits("user.slice", None, Some(512)).is_ok());
        let hi = create_cgroup("hi.slice", 8192, 1024).expect("create hi cgroup");
        let lo = create_cgroup("lo.slice", 8192, 256).expect("create lo cgroup");
        let hi_idx = get_cgroup_table()
            .iter()
            .position(|cg| cg.in_use && cg.id == hi)
            .expect("hi cgroup");
        let lo_idx = get_cgroup_table()
            .iter()
            .position(|cg| cg.in_use && cg.id == lo)
            .expect("lo cgroup");

        // Build minimal runnable tasks for the high and low share groups.
        let saved_60 = crate::scheduler::TASKS[60].take();
        let saved_61 = crate::scheduler::TASKS[61].take();
        let make_task = |cgid: u32| crate::types::Task {
            id: 60,
            name: "cg_test",
            comm: [0u8; 32],
            comm_len: 0,
            cmdline: [0u8; 128],
            cmdline_len: 0,
            rsp: 0,
            stack_addr: 0,
            state: crate::types::TaskState::Ready,
            fds: [crate::types::FileDescriptor::new(); crate::types::MAX_FDS],
            program_break: 0,
            program_break_start: 0,
            cwd: [0u8; 128],
            cwd_len: 1,
            parent_id: 0,
            pml4_phys: 0,
            exit_code: 0,
            is_user: false,
            uid: 0,
            gid: 0,
            euid: 0,
            egid: 0,
            saved_sigcontext: None,
            signal_mask: 0,
            pending_signals: 0,
            is_orphan: false,
            tgid: 60,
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
            cgroup_id: cgid,
            cgroup_charged_bytes: 0,
            mem_slot: 0,
            mem_owner: false,
        };
        crate::scheduler::TASKS[60] = Some(make_task(hi));
        crate::scheduler::TASKS[61] = Some(make_task(lo));

        let mut hi_picks = 0u32;
        let mut lo_picks = 0u32;
        while hi_picks + lo_picks < 1600 {
            refill_cgroup_credits();
            let mut best: Option<(u32, i64)> = None;
            for (id, idx) in [(hi, hi_idx), (lo, lo_idx)] {
                let c = CGROUP_TABLE[idx].cpu_credit;
                if c > 0 && best.map(|(_, bc)| c > bc).unwrap_or(true) {
                    best = Some((id, c));
                }
            }
            if let Some((id, _)) = best {
                charge_cgroup_cpu_tick(id);
                if id == hi {
                    hi_picks += 1;
                } else {
                    lo_picks += 1;
                }
            }
        }
        assert_eq!(hi_picks + lo_picks, 1600);
        assert!(
            hi_picks >= lo_picks * 3 && hi_picks <= lo_picks * 5,
            "weighted credit ratio should be about 4:1 (hi={}, lo={})",
            hi_picks,
            lo_picks
        );
        crate::scheduler::TASKS[60] = saved_60;
        crate::scheduler::TASKS[61] = saved_61;

        // Zero shares permanently gate the group; reset restores the configured credit.
        set_cgroup_limits("lo.slice", None, Some(0)).expect("zero shares");
        assert!(!cgroup_cpu_allowed(lo));
        assert_eq!(CGROUP_TABLE[lo_idx].cpu_credit, 0);
        set_cgroup_limits("lo.slice", None, Some(256)).expect("restore lo shares");
        assert!(cgroup_cpu_allowed(lo));
        CGROUP_TABLE[lo_idx].cpu_credit = 0;
        refill_cgroup_credits();
        assert!(CGROUP_TABLE[lo_idx].cpu_credit > 0);
        assert!(set_cgroup_limits("system.slice", None, Some(512)).is_ok());
        assert!(set_cgroup_limits("root", None, Some(1024)).is_ok());
        assert!(set_cgroup_limits("user.slice", None, Some(512)).is_ok());
        delete_cgroup("hi.slice").expect("delete hi cgroup");
        delete_cgroup("lo.slice").expect("delete lo cgroup");
    }
}

#[test]
fn test_pid_namespace_translation() {
    assert_eq!(translate_pid_to_namespace(42, 0), 42);
    assert_eq!(translate_pid_to_namespace(42, 1), 1042);
}
