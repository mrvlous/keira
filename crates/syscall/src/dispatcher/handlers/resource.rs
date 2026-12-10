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

//! Process resource limits (rlimit) system call handlers.

use keira_task::rlimit::{RLimit, RLIM_NLIMITS};
use keira_task::scheduler::{CURRENT_TASK_IDX, TASKS};

use crate::user_copy::{
    copy_from_user, copy_to_user, errno_to_ret, validate_user_ptr, EFAULT, EINVAL, EPERM, ESRCH,
};

/// Syscall 102: Get resource limits for the calling process.
pub fn handle_getrlimit(resource: u64, rlim_ptr: u64) -> u64 {
    let res = resource as usize;
    if res >= RLIM_NLIMITS {
        return errno_to_ret(EINVAL);
    }
    if rlim_ptr == 0 {
        return errno_to_ret(EFAULT);
    }
    let rlim_sz = core::mem::size_of::<RLimit>() as u64;
    // SAFETY: `rlim_ptr` is non-null; `validate_user_ptr` checks user bounds and writable pages.
    if let Err(e) = unsafe { validate_user_ptr(rlim_ptr, rlim_sz, true) } {
        return errno_to_ret(e);
    }
    // SAFETY: Interrupts are masked for `TASKS`; `rlim_ptr` was validated writable above.
    unsafe {
        let task_idx = CURRENT_TASK_IDX;
        let rlimit = match TASKS[task_idx] {
            Some(ref t) => t.rlimits[res],
            None => return errno_to_ret(ESRCH),
        };
        let bytes = core::slice::from_raw_parts(
            &rlimit as *const RLimit as *const u8,
            core::mem::size_of::<RLimit>(),
        );
        if let Err(e) = copy_to_user(rlim_ptr, bytes) {
            return errno_to_ret(e);
        }
    }
    0
}

/// Syscall 103: Set resource limits for the calling process.
pub fn handle_setrlimit(resource: u64, rlim_ptr: u64) -> u64 {
    let res = resource as usize;
    if res >= RLIM_NLIMITS {
        return errno_to_ret(EINVAL);
    }
    if rlim_ptr == 0 {
        return errno_to_ret(EFAULT);
    }
    let rlim_sz = core::mem::size_of::<RLimit>() as u64;
    // SAFETY: `rlim_ptr` is non-null; `validate_user_ptr` checks user bounds and readable pages.
    if let Err(e) = unsafe { validate_user_ptr(rlim_ptr, rlim_sz, false) } {
        return errno_to_ret(e);
    }
    let mut new_limit = RLimit { cur: 0, max: 0 };
    // SAFETY: `new_limit` is a stack `RLimit` exclusively borrowed for `RLimit`-byte writes.
    let bytes = unsafe {
        core::slice::from_raw_parts_mut(
            &mut new_limit as *mut RLimit as *mut u8,
            core::mem::size_of::<RLimit>(),
        )
    };
    // SAFETY: `rlim_ptr` was validated readable above and `bytes` spans `new_limit`.
    if let Err(e) = unsafe { copy_from_user(bytes, rlim_ptr) } {
        return errno_to_ret(e);
    }
    if new_limit.cur > new_limit.max {
        return errno_to_ret(EINVAL);
    }
    // SAFETY: Interrupts are masked in Ring 0 while updating `TASKS[CURRENT_TASK_IDX]`.
    unsafe {
        let task_idx = CURRENT_TASK_IDX;
        let task = match TASKS[task_idx] {
            Some(ref mut t) => t,
            None => return errno_to_ret(ESRCH),
        };
        if task.euid != 0 && new_limit.max > task.rlimits[res].max {
            return errno_to_ret(EPERM);
        }
        task.rlimits[res] = new_limit;
    }
    0
}

/// Syscall 104: Set and read resource limits of an arbitrary process.
pub fn handle_prlimit64(pid: u64, resource: u64, new_limit_ptr: u64, old_limit_ptr: u64) -> u64 {
    let res = resource as usize;
    if res >= RLIM_NLIMITS {
        return errno_to_ret(EINVAL);
    }
    let target_pid = pid as i32;
    if target_pid < 0 {
        return errno_to_ret(EINVAL);
    }

    let rlim_sz = core::mem::size_of::<RLimit>() as u64;
    if old_limit_ptr != 0 {
        // SAFETY: `old_limit_ptr` is non-null; `validate_user_ptr` checks writable user mappings.
        if let Err(e) = unsafe { validate_user_ptr(old_limit_ptr, rlim_sz, true) } {
            return errno_to_ret(e);
        }
    }
    if new_limit_ptr != 0 {
        // SAFETY: `new_limit_ptr` is non-null; `validate_user_ptr` checks readable user mappings.
        if let Err(e) = unsafe { validate_user_ptr(new_limit_ptr, rlim_sz, false) } {
            return errno_to_ret(e);
        }
    }

    let mut new_limit = RLimit { cur: 0, max: 0 };
    if new_limit_ptr != 0 {
        // SAFETY: `new_limit` is a stack `RLimit` exclusively borrowed for `RLimit`-byte writes.
        let bytes = unsafe {
            core::slice::from_raw_parts_mut(
                &mut new_limit as *mut RLimit as *mut u8,
                core::mem::size_of::<RLimit>(),
            )
        };
        // SAFETY: `new_limit_ptr` was validated readable above and `bytes` spans `new_limit`.
        if let Err(e) = unsafe { copy_from_user(bytes, new_limit_ptr) } {
            return errno_to_ret(e);
        }
        if new_limit.cur > new_limit.max {
            return errno_to_ret(EINVAL);
        }
    }

    // SAFETY: Interrupts are masked for `TASKS` access; `old_limit_ptr` was validated above.
    unsafe {
        let current_idx = CURRENT_TASK_IDX;
        let (caller_uid, caller_euid) = match TASKS[current_idx] {
            Some(ref t) => (t.uid, t.euid),
            None => (0, 0),
        };

        let target_idx = if target_pid == 0 {
            current_idx
        } else {
            let mut found = None;
            let tasks_ptr = &raw const TASKS;
            for (i, slot) in (*tasks_ptr)
                .iter()
                .enumerate()
                .take(keira_task::types::MAX_TASKS)
            {
                if let Some(ref t) = slot {
                    if t.id == target_pid as usize {
                        found = Some(i);
                        break;
                    }
                }
            }
            match found {
                Some(i) => i,
                None => return errno_to_ret(ESRCH),
            }
        };

        let target_task = match TASKS[target_idx] {
            Some(ref mut t) => t,
            None => return errno_to_ret(ESRCH),
        };

        if caller_euid != 0 && caller_uid != target_task.uid && caller_euid != target_task.euid {
            return errno_to_ret(EPERM);
        }

        if new_limit_ptr != 0 && caller_euid != 0 && new_limit.max > target_task.rlimits[res].max {
            return errno_to_ret(EPERM);
        }

        if old_limit_ptr != 0 {
            let old_limit = target_task.rlimits[res];
            let bytes = core::slice::from_raw_parts(
                &old_limit as *const RLimit as *const u8,
                core::mem::size_of::<RLimit>(),
            );
            if let Err(e) = copy_to_user(old_limit_ptr, bytes) {
                return errno_to_ret(e);
            }
        }

        if new_limit_ptr != 0 {
            target_task.rlimits[res] = new_limit;
        }
    }

    0
}
