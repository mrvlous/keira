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

//! Integration tests across task scheduling, security sandboxing, signals and cgroups.

use super::*;

#[test]
fn test_task_and_fd_capacities() {
    assert_eq!(MAX_TASKS, 64);
    assert_eq!(MAX_FDS, 32);
    assert_eq!(MAX_JOBS, 64);
}

#[test]
fn test_seccomp_strict_and_filter_modes() {
    seccomp_reset();
    set_seccomp_mode(SeccompMode::Strict);
    assert_eq!(get_seccomp_mode(), SeccompMode::Strict);

    // Allowed in strict: 1, 2, 7, 8, 15, 16, 52, 65
    assert!(check_syscall(1));
    assert!(check_syscall(2));
    assert!(check_syscall(7));
    assert!(check_syscall(15));
    assert!(check_syscall(52));

    // Denied in strict
    assert!(!check_syscall(10));
    assert!(!check_syscall(21)); // fork

    let (checked, violations, last_viol) = get_seccomp_stats();
    assert!(checked > 0);
    assert_eq!(violations, 2);
    assert_eq!(last_viol, 21);

    seccomp_reset();
    set_seccomp_mode(SeccompMode::Filter);

    // Initially all allowed in bitmask
    assert!(check_syscall(20));

    // Deny syscall 20
    seccomp_deny_syscall(20);
    assert!(!check_syscall(20));

    // Re-allow syscall 20
    seccomp_allow_syscall(20);
    assert!(check_syscall(20));

    seccomp_reset();
}

#[test]
fn test_mac_type_enforcement() {
    security::mac::reset_stats();
    security::mac::init_rules();

    // Permissive mode: access allowed even if violates rule
    set_mac_mode(MacMode::Permissive);
    assert_eq!(get_mac_mode(), MacMode::Permissive);
    assert!(check_path_access(2, "/etc/hostname", MAC_WRITE));

    // Enforcing mode: User (PID 2) cannot write to /etc/
    set_mac_mode(MacMode::Enforcing);
    assert_eq!(get_mac_mode(), MacMode::Enforcing);

    // User reading /bin/ is allowed
    assert!(check_path_access(2, "/bin/ls", MAC_READ));
    // User writing to /etc/hostname is forbidden
    assert!(!check_path_access(2, "/etc/hostname", MAC_WRITE));

    // System (PID 1) can write to /etc/
    assert!(check_path_access(1, "/etc/hostname", MAC_WRITE));

    let (checks, violations) = get_mac_stats();
    assert!(checks > 0);
    assert!(violations > 0);

    set_mac_mode(MacMode::Permissive);
}

#[test]
fn test_user_stack_and_auxv_setup() {
    let mut page = [0u8; 4096];
    let top_vaddr = 0x7FFFFFE00000 - 4096;
    let args = ["/bin/test_abi", "arg1", "arg2"];
    // SAFETY: `page` is a valid 4096-byte writable buffer disjoint from `args` and mapped at `top_vaddr` for this test.
    let rsp = unsafe { setup_user_stack_64(page.as_mut_ptr(), top_vaddr, &args, 0x400000) };
    assert!(rsp > top_vaddr);
    assert!(rsp < top_vaddr + 4096);
    assert_eq!(rsp % 16, 0);

    let offset = (rsp - top_vaddr) as usize;
    let argc = u64::from_le_bytes(page[offset..offset + 8].try_into().unwrap());
    assert_eq!(argc, 3);
}

#[test]
fn test_aslr_policy_lifecycle_and_offset_generation() {
    set_aslr_policy(ASLR_MODE_DISABLED);
    assert_eq!(get_aslr_policy(), ASLR_MODE_DISABLED);
    let (s0, m0, b0) = generate_task_aslr_offsets();
    assert_eq!(s0, 0);
    assert_eq!(m0, 0);
    assert_eq!(b0, 0);

    set_aslr_policy(ASLR_MODE_CONSERVATIVE);
    assert_eq!(get_aslr_policy(), ASLR_MODE_CONSERVATIVE);
    let (_s1, m1, b1) = generate_task_aslr_offsets();
    assert_eq!(m1, 0);
    assert_eq!(b1, 0);

    set_aslr_policy(ASLR_MODE_FULL);
    assert_eq!(get_aslr_policy(), ASLR_MODE_FULL);
    let (s2, m2, b2) = generate_task_aslr_offsets();
    assert_eq!(s2 % 4096, 0);
    assert_eq!(m2 % 4096, 0);
    assert_eq!(b2 % 4096, 0);

    let status = get_aslr_status();
    assert_eq!(status.policy, ASLR_MODE_FULL);
    assert!(status.stack_range_bytes > 0);
    assert!(status.mmap_range_bytes > 0);
    assert!(status.brk_range_bytes > 0);
}

#[test]
fn test_rlimit_lifecycle_and_constants() {
    let limits = default_rlimits();
    assert_eq!(limits.len(), RLIM_NLIMITS);
    assert_eq!(limits[RLIMIT_NOFILE].cur, 32);
    assert_eq!(limits[RLIMIT_NOFILE].max, 32);
    assert_eq!(resource_name(RLIMIT_NOFILE), "Max open files");
    assert_eq!(resource_unit(RLIMIT_NOFILE), "files");

    let mut buf = [0u8; 1024];
    let n = format_task_limits(&limits, &mut buf);
    assert!(n > 0);
    let s = core::str::from_utf8(&buf[..n]).unwrap();
    assert!(s.contains("Max open files"));
}
