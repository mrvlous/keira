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

//! Dynamic `/proc/net/dev` node reporting network interface metrics and telemetry.

use crate::proc::system::hooks::{NET_DEV_HOOK, NET_WIRELESS_HOOK};
use crate::proc::writer::BufWriter;
use core::fmt::Write;

/// Reads formatted wireless interface telemetry (`/proc/net/wireless`) into destination buffer.
pub fn read_net_wireless(buf: &mut [u8]) -> Result<usize, &'static str> {
    // SAFETY: `NET_WIRELESS_HOOK` is registered once at network init before ProcFS reads.
    if let Some(hook) = unsafe { NET_WIRELESS_HOOK } {
        return Ok(hook(buf));
    }

    let mut writer = BufWriter::new(buf);
    let _ = writeln!(
        writer,
        "Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE"
    );
    let _ = writeln!(
        writer,
        " face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22"
    );
    Ok(writer.len())
}

/// Reads formatted network device telemetry into destination buffer.
pub fn read_net_dev(buf: &mut [u8]) -> Result<usize, &'static str> {
    // SAFETY: `NET_DEV_HOOK` is registered once at network init before ProcFS reads.
    if let Some(hook) = unsafe { NET_DEV_HOOK } {
        return Ok(hook(buf));
    }

    let mut writer = BufWriter::new(buf);

    let _ = writeln!(
        writer,
        "Inter-|   Receive                                                |  Transmit"
    );
    let _ = writeln!(
        writer,
        " face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed"
    );

    let _ = writeln!(
        writer,
        "{:>6}: {:>8} {:>8}    0    0    0     0          0         0 {:>8} {:>8}    0    0    0     0       0          0",
        "lo", 0, 0, 0, 0
    );

    let _ = writeln!(
        writer,
        "{:>6}: {:>8} {:>8}    0    0    0     0          0         0 {:>8} {:>8}    0    0    0     0       0          0",
        "eth0", 0, 0, 0, 0
    );

    Ok(writer.len())
}
