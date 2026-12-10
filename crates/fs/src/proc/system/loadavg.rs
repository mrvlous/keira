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

//! Dynamic `/proc/loadavg` and `/proc/cmdline` system parameters.

use crate::proc::task::hooks::CURRENT_PID_HOOK;
use crate::proc::writer::BufWriter;
use core::fmt::Write;

/// Reads formatted system load average numbers into destination buffer.
pub fn read_loadavg(buf: &mut [u8]) -> Result<usize, &'static str> {
    // SAFETY: `CURRENT_PID_HOOK` is registered once at scheduler init before ProcFS reads.
    let curr_pid = unsafe { CURRENT_PID_HOOK.map(|f| f()).unwrap_or(0) };
    let mut writer = BufWriter::new(buf);
    let _ = writeln!(writer, "0.00 0.00 0.00 1/64 {}", curr_pid);
    Ok(writer.len())
}

/// Reads kernel bootloader command-line arguments into destination buffer.
pub fn read_cmdline(buf: &mut [u8]) -> Result<usize, &'static str> {
    let mut cmd_buf = [0u8; keira_core::MAX_CMDLINE_LEN];
    let len = keira_core::copy_boot_cmdline(&mut cmd_buf);
    let cmd_str = core::str::from_utf8(&cmd_buf[..len]).unwrap_or("quiet");
    let mut writer = BufWriter::new(buf);
    let _ = writeln!(writer, "{}", cmd_str);
    Ok(writer.len())
}
