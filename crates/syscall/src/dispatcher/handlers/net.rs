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

//! Network stack, socket and TLS connection system call handlers.

use keira_task::scheduler::{CURRENT_TASK_IDX, TASKS};
use keira_task::types::{FileDescriptor, MAX_FDS};

use crate::user_copy::{
    copy_to_user, errno_to_ret, read_user_string, validate_user_ptr, EAFNOSUPPORT, EBADF, EFAULT,
    EINVAL, EIO, EMFILE, ENFILE, ENOMEM, EPROTONOSUPPORT, ESRCH,
};

/// Syscall 24: Create an endpoint for communication.
pub fn handle_socket(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    // SAFETY: Ring 0 syscall masks interrupts while mutating `SOCKET_TABLE` and `TASKS`.
    unsafe {
        let sock_res = keira_net::socket::create_socket(arg1, arg2, arg3);
        match sock_res {
            Ok(sock_id) => {
                let task = &mut TASKS[CURRENT_TASK_IDX];
                if let Some(t) = task {
                    let max_open_limit =
                        (t.rlimits[keira_task::rlimit::RLIMIT_NOFILE].cur as usize).min(MAX_FDS);
                    let mut free_fd = None;
                    for (i, fd_entry) in t.fds.iter().enumerate().take(max_open_limit).skip(3) {
                        if !fd_entry.is_open {
                            free_fd = Some(i);
                            break;
                        }
                    }
                    if let Some(fd) = free_fd {
                        t.fds[fd] = FileDescriptor::new_socket(sock_id as u32, false);
                        fd as u64
                    } else {
                        let _ = keira_net::socket::close_socket(sock_id);
                        errno_to_ret(EMFILE)
                    }
                } else {
                    errno_to_ret(ESRCH)
                }
            }
            Err(_) => errno_to_ret(ENOMEM),
        }
    }
}

/// Syscall 25: Initiate a connection on a socket.
pub fn handle_connect(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    // SAFETY: `copy_from_user` validates `arg2`; `addr_buf` holds `copy_len` initialized bytes.
    unsafe {
        let fd = arg1 as usize;
        let addr_len = arg3 as usize;
        if !(2..=1024).contains(&addr_len) {
            return errno_to_ret(EINVAL);
        }
        let mut addr_buf = [0u8; 110];
        let copy_len = addr_len.min(addr_buf.len());
        if let Err(e) = crate::user_copy::copy_from_user(&mut addr_buf[..copy_len], arg2) {
            return errno_to_ret(e);
        }
        let task = &mut TASKS[CURRENT_TASK_IDX];
        if let Some(t) = task {
            if fd < MAX_FDS && t.fds[fd].is_open && t.fds[fd].is_socket {
                let sock_id = t.fds[fd].socket_id as u64;
                match keira_net::socket::connect_socket(sock_id, addr_buf.as_ptr(), copy_len as u64)
                {
                    Ok(()) => 0,
                    Err(_) => errno_to_ret(EINVAL),
                }
            } else {
                errno_to_ret(EBADF)
            }
        } else {
            errno_to_ret(ESRCH)
        }
    }
}

/// Validates that `fd` refers to an open socket descriptor in the active task.
///
/// # Safety
/// Caller must ensure `CURRENT_TASK_IDX` is a valid task slot index.
unsafe fn ensure_open_socket_fd(fd: usize) -> Result<(), u64> {
    if let Some(t) = &TASKS[CURRENT_TASK_IDX] {
        if fd < MAX_FDS && t.fds[fd].is_open && t.fds[fd].is_socket {
            Ok(())
        } else {
            Err(errno_to_ret(EBADF))
        }
    } else {
        Err(errno_to_ret(ESRCH))
    }
}

/// Syscall 26: Mark a socket as passive listener for incoming connections.
pub fn handle_listen(arg1: u64, _arg2: u64) -> u64 {
    // SAFETY: Ring 0 syscall masks interrupts while reading `TASKS[CURRENT_TASK_IDX]`.
    match unsafe { ensure_open_socket_fd(arg1 as usize) } {
        Ok(()) => errno_to_ret(crate::user_copy::ENOSYS),
        Err(e) => e,
    }
}

/// Syscall 27: Accept an incoming connection on a listening socket.
pub fn handle_accept(arg1: u64, _arg2: u64, _arg3: u64) -> u64 {
    // SAFETY: Ring 0 syscall masks interrupts while reading `TASKS[CURRENT_TASK_IDX]`.
    match unsafe { ensure_open_socket_fd(arg1 as usize) } {
        Ok(()) => errno_to_ret(crate::user_copy::ENOSYS),
        Err(e) => e,
    }
}

/// Syscall 33: Establish or upgrade an active TCP socket to TLS 1.3 transport.
pub fn handle_tls_connect(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    if arg2 != 0 && (arg1 as usize) < MAX_FDS {
        let fd = arg1 as usize;
        // SAFETY: `fd < MAX_FDS` was checked and interrupts are masked while reading `TASKS`.
        let sock_id = unsafe {
            let task = &TASKS[CURRENT_TASK_IDX];
            if let Some(t) = task {
                if t.fds[fd].is_open && t.fds[fd].socket_id > 0 {
                    t.fds[fd].socket_id
                } else {
                    return errno_to_ret(EBADF);
                }
            } else {
                return errno_to_ret(ESRCH);
            }
        };

        let mut host_buf = [0u8; 128];
        // SAFETY: `read_user_string` checks null, user bounds and page mappings into `host_buf`.
        let len = match unsafe { read_user_string(arg2 as *const u8, &mut host_buf) } {
            Ok(l) => l,
            Err(e) => return errno_to_ret(e),
        };
        let host_str = match core::str::from_utf8(&host_buf[..len]) {
            Ok(s) => s,
            Err(_) => return errno_to_ret(EINVAL),
        };
        let allow_insecure = (arg3 & 1) != 0;
        // SAFETY: `sock_id` belongs to an open socket fd and `host_str` is valid UTF-8.
        let tls_res = unsafe {
            keira_net::socket::upgrade_socket_tls(sock_id as u64, host_str, allow_insecure)
        };
        if tls_res.is_ok() {
            return 0;
        }
        return errno_to_ret(EIO);
    }

    let host_ptr = arg1 as *const u8;
    let mut host_buf = [0u8; 64];
    // SAFETY: `read_user_string` checks null, user bounds and page mappings into `host_buf`.
    let len = match unsafe { read_user_string(host_ptr, &mut host_buf) } {
        Ok(l) => l,
        Err(e) => return errno_to_ret(e),
    };
    if let Ok(host_str) = core::str::from_utf8(&host_buf[..len]) {
        if keira_net::tls::tls_probe_connect(host_str).is_ok() {
            0
        } else {
            errno_to_ret(EIO)
        }
    } else {
        errno_to_ret(EINVAL)
    }
}

/// Syscall 76: Configure kernel firewall and packet filtering rules.
pub fn handle_netfilter(arg1: u64, arg2: u64, arg3: u64) -> u64 {
    let cmd = arg1 as u32;
    if cmd == keira_net::filter::NETFILTER_CMD_ADD_RULE && arg2 != 0 {
        let rule_ptr = arg2 as *const u8;
        let mut spec_buf = [0u8; 128];
        // SAFETY: `read_user_string` checks null, user bounds and page mappings into `spec_buf`.
        let len = match unsafe { read_user_string(rule_ptr, &mut spec_buf) } {
            Ok(l) => l,
            Err(e) => return errno_to_ret(e),
        };
        if let Ok(spec_str) = core::str::from_utf8(&spec_buf[..len]) {
            let mut parts = spec_str.split_whitespace();
            let chain = parts.next().unwrap_or("INPUT");
            let proto = parts.next().unwrap_or("TCP");
            let dport = parts
                .next()
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(0);
            let action = parts.next().unwrap_or("ACCEPT");
            let src_ip = parts.next().unwrap_or("0.0.0.0/0");
            let dst_ip = parts.next().unwrap_or("0.0.0.0/0");

            return match keira_net::filter::add_rule(chain, proto, dport, action, src_ip, dst_ip) {
                Ok(idx) => idx as u64,
                Err(_) => errno_to_ret(EINVAL),
            };
        } else {
            return errno_to_ret(EINVAL);
        }
    }

    // SAFETY: `sys_netfilter` treats `arg2` as an integer rule index without pointer dereference.
    unsafe { keira_net::filter::sys_netfilter(cmd, arg2, arg3).unwrap_or(errno_to_ret(EINVAL)) }
}

/// Syscall 89: Transmit an ICMP ping packet to target IPv4 address and return round-trip latency.
pub fn handle_ping(arg1: u64, _arg2: u64) -> u64 {
    let target_ip_ptr = arg1 as *const u8;
    let mut ip_buf = [0u8; 64];
    // SAFETY: `read_user_string` checks null, user bounds and page mappings into `ip_buf`.
    let len = match unsafe { read_user_string(target_ip_ptr, &mut ip_buf) } {
        Ok(l) => l,
        Err(e) => return errno_to_ret(e),
    };
    if let Ok(target_str) = core::str::from_utf8(&ip_buf[..len]) {
        // SAFETY: `target_str` is valid UTF-8; Ring 0 serializes network device transmission.
        unsafe {
            match keira_net::icmp::send_ping(target_str) {
                Ok(rtt_ms) => rtt_ms,
                Err(_) => errno_to_ret(EIO),
            }
        }
    } else {
        errno_to_ret(EINVAL)
    }
}

/// Syscall 105: Create an interconnected pair of anonymous sockets.
pub fn handle_socketpair(domain: u64, socket_type: u64, protocol: u64, sv_ptr: u64) -> u64 {
    // SAFETY: `validate_user_ptr` verifies `sv_ptr`; `fds` spans 8 bytes and `TASKS` is masked.
    unsafe {
        if let Err(e) = validate_user_ptr(sv_ptr, 8, true) {
            return errno_to_ret(e);
        }

        let task = &mut TASKS[CURRENT_TASK_IDX];
        if let Some(t) = task {
            let max_open_limit =
                (t.rlimits[keira_task::rlimit::RLIMIT_NOFILE].cur as usize).min(MAX_FDS);

            let mut free_fds = [None, None];
            let mut found = 0;
            for (i, fd_entry) in t.fds.iter().enumerate().take(max_open_limit).skip(3) {
                if !fd_entry.is_open {
                    free_fds[found] = Some(i);
                    found += 1;
                    if found == 2 {
                        break;
                    }
                }
            }

            let (Some(fd1), Some(fd2)) = (free_fds[0], free_fds[1]) else {
                return errno_to_ret(EMFILE);
            };

            match keira_net::socket::create_socketpair(domain, socket_type, protocol) {
                Ok((sock1_id, sock2_id)) => {
                    t.fds[fd1] = FileDescriptor::new_socket(sock1_id as u32, false);
                    t.fds[fd2] = FileDescriptor::new_socket(sock2_id as u32, false);

                    let fds: [i32; 2] = [fd1 as i32, fd2 as i32];
                    let fds_bytes = core::slice::from_raw_parts(fds.as_ptr() as *const u8, 8);
                    if copy_to_user(sv_ptr, fds_bytes).is_err() {
                        let _ = keira_net::socket::close_socket(sock1_id);
                        let _ = keira_net::socket::close_socket(sock2_id);
                        t.fds[fd1] = FileDescriptor::new();
                        t.fds[fd2] = FileDescriptor::new();
                        return errno_to_ret(EFAULT);
                    }
                    0
                }
                Err("Domain not supported") => errno_to_ret(EAFNOSUPPORT),
                Err("Socket type not supported") => errno_to_ret(EPROTONOSUPPORT),
                Err(_) => errno_to_ret(ENFILE),
            }
        } else {
            errno_to_ret(ESRCH)
        }
    }
}

/// Syscall 110: Resolve a domain name to IPv4 address via UDP 53 DNS.
pub fn handle_dns_resolve(arg1: u64, arg2: u64) -> u64 {
    let host_ptr = arg1 as *const u8;
    let mut host_buf = [0u8; 128];
    // SAFETY: `read_user_string` checks null, user bounds and page mappings into `host_buf`.
    let len = match unsafe { read_user_string(host_ptr, &mut host_buf) } {
        Ok(l) => l,
        Err(e) => return errno_to_ret(e),
    };
    if len == 0 {
        return errno_to_ret(EINVAL);
    }
    // SAFETY: `validate_user_ptr` checks `arg2` bounds and writable page mappings for 4 bytes.
    if let Err(e) = unsafe { validate_user_ptr(arg2, 4, true) } {
        return errno_to_ret(e);
    }
    if let Ok(host_str) = core::str::from_utf8(&host_buf[..len]) {
        // SAFETY: `arg2` was validated writable for 4 bytes and Ring 0 serializes DNS queries.
        unsafe {
            match keira_net::dns::resolve_domain(host_str) {
                Ok(ip) => {
                    if copy_to_user(arg2, &ip).is_ok() {
                        0
                    } else {
                        errno_to_ret(EFAULT)
                    }
                }
                Err(_) => errno_to_ret(EIO),
            }
        }
    } else {
        errno_to_ret(EINVAL)
    }
}
