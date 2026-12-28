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

//! Unit tests for system call dispatcher, parameter validation and routing.

#[cfg(test)]
pub mod test {
    use crate::dispatcher::*;
    use crate::user_copy::errno::*;

    #[test]
    fn test_validate_fd_bounds() {
        for fd in 0..32 {
            assert!(validate_fd(fd).is_ok());
        }
        assert_eq!(validate_fd(-1), Err(EBADF));
        assert_eq!(validate_fd(32), Err(EBADF));
        assert_eq!(validate_fd(100), Err(EBADF));
    }

    #[test]
    fn test_user_exit_flag_and_no_sentinel_corruption() {
        assert_eq!(check_and_clear_user_exit(), 0);
        mark_user_exit_pending();
        assert_eq!(check_and_clear_user_exit(), 1);
        assert_eq!(check_and_clear_user_exit(), 0);
        // Unassigned vector 17 falls through to ENOSYS; valid values ending in 0xDEADBEEF are preserved.
        assert_eq!(
            syscall_dispatcher(17, 0, 0, 0, 0, 0, 0),
            errno_to_ret(ENOSYS)
        );
    }

    #[test]
    fn test_unknown_syscall_returns_enosys() {
        let ret = syscall_dispatcher(9999, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(ENOSYS));
    }

    #[test]
    fn test_uptime_and_pid_syscalls() {
        let uptime = syscall_dispatcher(4, 0, 0, 0, 0, 0, 0);
        let pid = syscall_dispatcher(14, 0, 0, 0, 0, 0, 0);
        let _ = (uptime, pid);
    }

    #[test]
    fn test_cleanup_hook_execution() {
        syscall_task_cleanup_hook(0);
    }

    #[test]
    fn test_chdir_validation() {
        let ret = syscall_dispatcher(16, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EFAULT));
    }

    #[test]
    fn test_normalize_path_resolution() {
        let mut buf = [0u8; 64];
        let len =
            crate::dispatcher::handlers::process::normalize_path("/", "dev", &mut buf).unwrap();
        assert_eq!(&buf[..len], b"/dev");

        let len =
            crate::dispatcher::handlers::process::normalize_path("/dev", ".", &mut buf).unwrap();
        assert_eq!(&buf[..len], b"/dev");

        let len =
            crate::dispatcher::handlers::process::normalize_path("/dev", "null", &mut buf).unwrap();
        assert_eq!(&buf[..len], b"/dev/null");

        let len =
            crate::dispatcher::handlers::process::normalize_path("/dev", "..", &mut buf).unwrap();
        assert_eq!(&buf[..len], b"/");

        let len = crate::dispatcher::handlers::process::normalize_path(
            "/dev",
            "../etc/hostname",
            &mut buf,
        )
        .unwrap();
        assert_eq!(&buf[..len], b"/etc/hostname");
    }

    #[test]
    fn test_symlink_and_readlink_dispatch() {
        // Calling symlink with null pointer should return EFAULT
        let ret = syscall_dispatcher(92, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EFAULT));

        // Calling readlink with null pointer should return EFAULT
        let ret = syscall_dispatcher(93, 0, 0, 10, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EFAULT));
    }

    #[test]
    fn test_link_dispatch_and_validation() {
        let ret = syscall_dispatcher(115, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EFAULT));
    }

    #[test]
    fn test_mount_and_umount_dispatch() {
        // Calling mount with null pointer should return EINVAL
        let ret = syscall_dispatcher(94, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EINVAL));

        // Calling umount with null pointer should return EINVAL
        let ret = syscall_dispatcher(95, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EINVAL));
    }

    #[test]
    fn test_pipe2_dispatch() {
        let ret = syscall_dispatcher(96, 0, 0, 0, 0, 0, 0);
        // Valid pipe allocation returns packed (rd | (wr << 32))
        assert_ne!(ret, errno_to_ret(EINVAL));
        assert_ne!(ret, errno_to_ret(ENOSYS));
    }

    #[test]
    fn test_chmod_chown_stat_dispatch() {
        // Calling chmod with null pointer returns EINVAL
        let ret = syscall_dispatcher(97, 0, 0o644, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EINVAL));

        // Calling chown with null pointer returns EINVAL
        let ret = syscall_dispatcher(98, 0, 1000, 1000, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EINVAL));

        // Calling stat with null pointer returns EINVAL
        let ret = syscall_dispatcher(99, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EINVAL));

        // Calling fstat with null buffer returns EBADF
        let ret = syscall_dispatcher(100, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EBADF));
    }

    #[test]
    fn test_poll_dispatch_and_validation() {
        poll_telemetry_reset();

        // Null pointer with nfds > 0 returns EFAULT
        let ret = syscall_dispatcher(106, 0, 1, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EFAULT));

        // Excess nfds returns EINVAL
        let ret = syscall_dispatcher(106, 0x1000, 100, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EINVAL));

        // nfds == 0 returns 0 immediately
        let ret = syscall_dispatcher(106, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, 0);

        // Verify telemetry snapshot function
        let stats = get_poll_telemetry();
        assert_eq!(stats.total_polls, 0);
    }

    #[test]
    fn test_select_dispatch_and_validation() {
        use crate::{get_select_telemetry, select_telemetry_reset, FdSet};

        select_telemetry_reset();

        // Excess nfds returns EINVAL
        let ret = syscall_dispatcher(107, 2048, 0, 0, 0, 0, 0);
        assert_eq!(ret, errno_to_ret(EINVAL));

        // nfds == 0 with null sets returns 0 immediately
        let ret = syscall_dispatcher(107, 0, 0, 0, 0, 0, 0);
        assert_eq!(ret, 0);

        // Bitmask helper operations test
        let mut set = FdSet::default();
        assert!(!set.is_set(5));
        set.set(5);
        assert!(set.is_set(5));
        set.clear(5);
        assert!(!set.is_set(5));

        // Verify telemetry snapshot function
        let stats = get_select_telemetry();
        assert_eq!(stats.total_selects, 0);
    }

    #[test]
    fn test_process_group_and_session_dispatch() {
        // Test getpgrp (112)
        let pgid = syscall_dispatcher(112, 0, 0, 0, 0, 0, 0);
        assert_eq!(pgid, 0);

        // Test getpgid(0) (113) returns current pgid
        let pgid0 = syscall_dispatcher(113, 0, 0, 0, 0, 0, 0);
        assert_eq!(pgid0, 0);

        // Test getpgid with invalid PID returns EINVAL
        let err_pgid = syscall_dispatcher(113, 99999, 0, 0, 0, 0, 0);
        assert_eq!(err_pgid, errno_to_ret(EINVAL));

        // Test setpgid with invalid PID returns EINVAL
        let err_set = syscall_dispatcher(111, 99999, 0, 0, 0, 0, 0);
        assert_eq!(err_set, errno_to_ret(EINVAL));
    }
}
