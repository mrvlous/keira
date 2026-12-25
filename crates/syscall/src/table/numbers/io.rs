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

//! File and descriptor I/O system call numbers.

pub const SYS_OPEN: u64 = 6;
pub const SYS_READ: u64 = 7;
pub const SYS_WRITE: u64 = 8;
pub const SYS_CLOSE: u64 = 9;
pub const SYS_LSEEK: u64 = 10;
pub const SYS_SPLICE: u64 = 47;
pub const SYS_VMSPLICE: u64 = 48;
pub const SYS_SYNC: u64 = 70;
pub const SYS_FSYNC: u64 = 71;
pub const SYS_FCNTL: u64 = 72;
pub const SYS_IOCTL: u64 = 73;
pub const SYS_DUP: u64 = 84;
pub const SYS_DUP2: u64 = 85;
pub const SYS_GETDENTS: u64 = 86;
pub const SYS_UNLINK: u64 = 87;
pub const SYS_MKDIR: u64 = 88;
pub const SYS_SYMLINK: u64 = 92;
pub const SYS_READLINK: u64 = 93;
pub const SYS_MOUNT: u64 = 94;
pub const SYS_UMOUNT: u64 = 95;
pub const SYS_CHMOD: u64 = 97;
pub const SYS_CHOWN: u64 = 98;
pub const SYS_STAT: u64 = 99;
pub const SYS_FSTAT: u64 = 100;
pub const SYS_POLL: u64 = 106;
pub const SYS_SELECT: u64 = 107;
pub const SYS_LINK: u64 = 115;
