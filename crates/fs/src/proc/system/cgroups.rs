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

//! Dynamic `/proc/cgroups` node reporting hierarchy, memory and CPU telemetry.

use super::hooks::CGROUP_HOOK;

/// Reads cgroup telemetry into `buf` using the registered scheduler hook.
pub fn read_cgroups(buf: &mut [u8]) -> Result<usize, &'static str> {
    // SAFETY: `CGROUP_HOOK` is registered once at scheduler init before ProcFS reads.
    if let Some(hook) = unsafe { CGROUP_HOOK } {
        let written = hook(buf);
        if written > 0 {
            return Ok(written);
        }
    }
    Err("Cgroup telemetry unavailable")
}
