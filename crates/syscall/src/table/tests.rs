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

//! Unit tests for system call table numbering and vector categorization.

#[cfg(test)]
pub mod test {
    use crate::table::*;

    #[test]
    fn test_syscall_number_constants() {
        assert_eq!(SYS_PUTC, 1);
        assert_eq!(SYS_EXIT, 2);
        assert_eq!(SYS_OPEN, 6);
        assert_eq!(SYS_READ, 7);
        assert_eq!(SYS_WRITE, 8);
        assert_eq!(SYS_MMAP, 20);
        assert_eq!(SYS_SOCKET, 24);
        assert_eq!(SYS_CONNECT, 25);
        assert_eq!(SYS_LISTEN, 26);
        assert_eq!(SYS_ACCEPT, 27);
        assert_eq!(SYS_FORK, 30);
        assert_eq!(SYS_KVM_CREATE_VM, 42);
        assert_eq!(SYS_KVM_RUN_VCPU, 43);
        assert_eq!(SYS_DUP2, 85);
        assert_eq!(SYS_GETDENTS, 86);
        assert_eq!(SYS_UNLINK, 87);
        assert_eq!(SYS_MKDIR, 88);
        assert_eq!(SYS_PING, 89);
        assert_eq!(SYS_GETEUID, 90);
        assert_eq!(SYS_GETEGID, 91);
        assert_eq!(SYS_SYMLINK, 92);
        assert_eq!(SYS_READLINK, 93);
        assert_eq!(SYS_CHMOD, 97);
        assert_eq!(SYS_CHOWN, 98);
        assert_eq!(SYS_STAT, 99);
        assert_eq!(SYS_FSTAT, 100);
        assert_eq!(SYS_GETRANDOM, 101);
        assert_eq!(SYS_GETRLIMIT, 102);
        assert_eq!(SYS_SETRLIMIT, 103);
        assert_eq!(SYS_PRLIMIT64, 104);
        assert_eq!(SYS_SOCKETPAIR, 105);
        assert_eq!(SYS_POLL, 106);
        assert_eq!(SYS_DNS_RESOLVE, 110);
        assert_eq!(SYS_SETPGID, 111);
        assert_eq!(SYS_GETPGRP, 112);
        assert_eq!(SYS_GETPGID, 113);
        assert_eq!(SYS_SETSID, 114);
        assert_eq!(SYS_LINK, 115);
    }

    #[test]
    fn test_syscall_name_resolutions() {
        assert_eq!(syscall_name(SYS_PUTC), "sys_putc");
        assert_eq!(syscall_name(SYS_EXIT), "sys_exit");
        assert_eq!(syscall_name(SYS_OPEN), "sys_open");
        assert_eq!(syscall_name(SYS_MMAP), "sys_mmap");
        assert_eq!(syscall_name(SYS_SOCKET), "sys_socket");
        assert_eq!(syscall_name(SYS_CONNECT), "sys_connect");
        assert_eq!(syscall_name(SYS_LISTEN), "sys_listen");
        assert_eq!(syscall_name(SYS_ACCEPT), "sys_accept");
        assert_eq!(syscall_name(SYS_FORK), "sys_fork");
        assert_eq!(syscall_name(SYS_KVM_CREATE_VM), "sys_kvm_create_vm");
        assert_eq!(syscall_name(SYS_KVM_RUN_VCPU), "sys_kvm_run_vcpu");
        assert_eq!(syscall_name(SYS_DUP2), "sys_dup2");
        assert_eq!(syscall_name(SYS_GETDENTS), "sys_getdents");
        assert_eq!(syscall_name(SYS_UNLINK), "sys_unlink");
        assert_eq!(syscall_name(SYS_MKDIR), "sys_mkdir");
        assert_eq!(syscall_name(SYS_PING), "sys_ping");
        assert_eq!(syscall_name(SYS_GETEUID), "sys_geteuid");
        assert_eq!(syscall_name(SYS_GETEGID), "sys_getegid");
        assert_eq!(syscall_name(SYS_SYMLINK), "sys_symlink");
        assert_eq!(syscall_name(SYS_READLINK), "sys_readlink");
        assert_eq!(syscall_name(SYS_CHMOD), "sys_chmod");
        assert_eq!(syscall_name(SYS_CHOWN), "sys_chown");
        assert_eq!(syscall_name(SYS_STAT), "sys_stat");
        assert_eq!(syscall_name(SYS_FSTAT), "sys_fstat");
        assert_eq!(syscall_name(SYS_GETRANDOM), "sys_getrandom");
        assert_eq!(syscall_name(SYS_GETRLIMIT), "sys_getrlimit");
        assert_eq!(syscall_name(SYS_SETRLIMIT), "sys_setrlimit");
        assert_eq!(syscall_name(SYS_PRLIMIT64), "sys_prlimit64");
        assert_eq!(syscall_name(SYS_SOCKETPAIR), "sys_socketpair");
        assert_eq!(syscall_name(SYS_POLL), "sys_poll");
        assert_eq!(syscall_name(SYS_SELECT), "sys_select");
        assert_eq!(syscall_name(SYS_DNS_RESOLVE), "sys_dns_resolve");
        assert_eq!(syscall_name(SYS_SETPGID), "sys_setpgid");
        assert_eq!(syscall_name(SYS_GETPGRP), "sys_getpgrp");
        assert_eq!(syscall_name(SYS_GETPGID), "sys_getpgid");
        assert_eq!(syscall_name(SYS_SETSID), "sys_setsid");
        assert_eq!(syscall_name(SYS_LINK), "sys_link");
        assert_eq!(syscall_name(999), "sys_unknown");
    }

    #[test]
    fn test_syscall_categories() {
        assert!(is_valid_syscall(SYS_OPEN));
        assert!(is_valid_syscall(SYS_MKDIR));
        assert!(is_valid_syscall(SYS_SYMLINK));
        assert!(is_valid_syscall(SYS_READLINK));
        assert!(is_valid_syscall(SYS_CHMOD));
        assert!(is_valid_syscall(SYS_CHOWN));
        assert!(is_valid_syscall(SYS_STAT));
        assert!(is_valid_syscall(SYS_FSTAT));
        assert!(is_valid_syscall(SYS_LINK));
        assert!(is_valid_syscall(SYS_POLL));
        assert!(is_valid_syscall(SYS_SELECT));
        assert!(!is_valid_syscall(999));

        assert!(is_io_syscall(SYS_OPEN));
        assert!(is_io_syscall(SYS_WRITE));
        assert!(is_io_syscall(SYS_MKDIR));
        assert!(is_io_syscall(SYS_SYMLINK));
        assert!(is_io_syscall(SYS_READLINK));
        assert!(is_io_syscall(SYS_CHMOD));
        assert!(is_io_syscall(SYS_CHOWN));
        assert!(is_io_syscall(SYS_STAT));
        assert!(is_io_syscall(SYS_FSTAT));
        assert!(is_io_syscall(SYS_LINK));
        assert!(is_io_syscall(SYS_POLL));
        assert!(is_io_syscall(SYS_SELECT));
        assert!(!is_io_syscall(SYS_MMAP));

        assert!(is_memory_syscall(SYS_MMAP));
        assert!(is_memory_syscall(SYS_BRK));
        assert!(!is_memory_syscall(SYS_FORK));

        assert!(is_process_syscall(SYS_FORK));
        assert!(is_process_syscall(SYS_EXIT));
        assert!(is_process_syscall(SYS_SETPGID));
        assert!(is_process_syscall(SYS_GETPGRP));
        assert!(is_process_syscall(SYS_GETPGID));
        assert!(is_process_syscall(SYS_SETSID));
        assert!(!is_process_syscall(SYS_READ));

        assert!(is_ipc_syscall(SYS_PIPE));
        assert!(is_ipc_syscall(SYS_FUTEX));
        assert!(!is_ipc_syscall(SYS_OPEN));
    }
}
