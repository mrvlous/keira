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

//! Dynamic `/proc/net/udp` node reporting active kernel UDP sockets.

use crate::proc::system::hooks::NET_UDP_HOOK;
use crate::proc::writer::BufWriter;
use core::fmt::Write;

/// Reads formatted active UDP socket table into destination buffer.
pub fn read_net_udp(buf: &mut [u8]) -> Result<usize, &'static str> {
    // SAFETY: `NET_UDP_HOOK` is registered once at network init before ProcFS reads.
    if let Some(hook) = unsafe { NET_UDP_HOOK } {
        return Ok(hook(buf));
    }

    let mut writer = BufWriter::new(buf);

    let _ = writeln!(
        writer,
        "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode ref pointer drops"
    );

    Ok(writer.len())
}
