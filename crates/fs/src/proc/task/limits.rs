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

//! Dynamic `/proc/[pid]/limits` process resource boundaries inspection node.

use super::hooks::TASK_LIMITS_HOOK;

/// Reads task resource limits for the given process ID into the buffer.
pub fn read_task_limits(pid: usize, buf: &mut [u8]) -> Result<usize, &'static str> {
    // SAFETY: `TASK_LIMITS_HOOK` is registered once at scheduler init before ProcFS reads.
    if let Some(hook) = unsafe { TASK_LIMITS_HOOK } {
        if let Some(bytes) = hook(pid, buf) {
            return Ok(bytes);
        }
    }
    Err("Process not found")
}
