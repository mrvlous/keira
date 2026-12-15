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

//! Integration tests for the system call subsystem.

use crate::*;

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
fn test_syscall_table_mapping_and_execution() {
    let ret = syscall_dispatcher(9999, 0, 0, 0, 0, 0, 0);
    assert_eq!(ret, errno_to_ret(ENOSYS));

    assert_eq!(table::syscall_name(SYS_PUTC), "sys_putc");
    assert_eq!(table::syscall_name(SYS_EXIT), "sys_exit");
    assert_eq!(table::syscall_name(SYS_OPEN), "sys_open");
    assert_eq!(table::syscall_name(SYS_FORK), "sys_fork");
}

#[test]
fn test_tss_and_stack_configuration() {
    // SAFETY: `set_kernel_stack` and `TSS_ARRAY[0]` are accessed in an isolated test and `stack_addr` is never dereferenced.
    unsafe {
        let stack_addr = 0xFFFF_8000_2000_4000usize;
        set_kernel_stack(stack_addr);
        #[cfg(target_arch = "x86_64")]
        {
            let rsp0 = TSS_ARRAY[0].rsp0;
            assert_eq!(rsp0, stack_addr as u64);
        }
        #[cfg(target_arch = "x86")]
        {
            let esp0 = TSS_ARRAY[0].esp0;
            assert_eq!(esp0, stack_addr as u32);
        }
    }
}

#[test]
fn test_user_pointer_validation_boundaries() {
    // SAFETY: Zero-length `validate_user_ptr` returns immediately without traversing page tables.
    assert!(unsafe { validate_user_ptr(0, 0, false) }.is_ok());
    // SAFETY: Null address fails the lower-bound check before any page table traversal.
    assert_eq!(unsafe { validate_user_ptr(0, 32, false) }, Err(EFAULT));
    // SAFETY: `USER_MAX_ADDR` exceeds the valid user range and rejects before accessing page tables.
    assert_eq!(
        unsafe { validate_user_ptr(USER_MAX_ADDR, 32, false) },
        Err(EFAULT)
    );
}

#[test]
fn test_errno_translation_and_ret() {
    assert_eq!(errno_to_ret(EPERM), (-1i64) as u64);
    assert_eq!(errno_to_ret(EBADF), (-9i64) as u64);
    assert_eq!(ret_to_errno((-9i64) as u64), Some(9));
}

#[test]
fn test_exception_name_and_signals() {
    assert_eq!(exception::exception_name(0), "Division by Zero (#DE)");
    assert_eq!(
        exception::signal_name(keira_task::signal::SIGSEGV),
        "SIGSEGV"
    );
}

#[test]
fn test_netfilter_syscall_mapping() {
    assert_eq!(table::syscall_name(SYS_NETFILTER), "sys_netfilter");
}

#[test]
fn test_socketpair_syscall_mapping() {
    assert_eq!(table::syscall_name(SYS_SOCKETPAIR), "sys_socketpair");
}

#[test]
fn test_dns_resolve_syscall_mapping_and_handling() {
    assert_eq!(table::syscall_name(SYS_DNS_RESOLVE), "sys_dns_resolve");
    assert_eq!(
        dispatcher::syscall_dispatcher(SYS_DNS_RESOLVE, 0, 0, 0, 0, 0, 0),
        errno_to_ret(EFAULT)
    );
}

#[test]
fn test_uname_syscall_mapping_and_handling() {
    assert_eq!(table::syscall_name(SYS_UNAME), "sys_uname");
    assert_eq!(
        dispatcher::syscall_dispatcher(SYS_UNAME, 0, 0, 0, 0, 0, 0),
        errno_to_ret(EFAULT)
    );
}

#[test]
fn test_reboot_syscall_mapping_and_handling() {
    assert_eq!(table::syscall_name(SYS_REBOOT), "sys_reboot");
    assert_eq!(
        dispatcher::syscall_dispatcher(SYS_REBOOT, 0, 0, 0, 0, 0, 0),
        errno_to_ret(EINVAL)
    );
    assert_eq!(
        dispatcher::syscall_dispatcher(SYS_REBOOT, 0xfee1dead, 672274793, 0xdeadbeef, 0, 0, 0),
        errno_to_ret(EINVAL)
    );
    assert_eq!(
        dispatcher::syscall_dispatcher(SYS_REBOOT, 0xfee1dead, 672274793, 0x01234567, 0, 0, 0),
        0
    );
}
