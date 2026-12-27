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

//! Resource quota limits and memory enforcement accounting.

pub mod limits {
    use crate::cgroups::namespace::table::{parse_u32, CGROUP_TABLE};

    /// Updates memory and CPU share limits for the cgroup matching `name_or_id`.
    ///
    /// # Safety
    ///
    /// Mutates the global `static mut CGROUP_TABLE` array without synchronization. Callers
    /// must guarantee exclusive access to `CGROUP_TABLE` and ensure no concurrent readers,
    /// writers or `'static` slice references from `get_cgroup_table` are active.
    pub unsafe fn set_cgroup_limits(
        name_or_id: &str,
        max_mem: Option<u64>,
        cpu_shares: Option<u32>,
    ) -> Result<(), &'static str> {
        for slot in CGROUP_TABLE.iter_mut() {
            if slot.in_use
                && (slot.name_str() == name_or_id || parse_u32(name_or_id) == Ok(slot.id))
            {
                if let Some(mem) = max_mem {
                    slot.max_memory_bytes = mem;
                }
                if let Some(shares) = cpu_shares {
                    slot.max_cpu_shares = shares;
                    slot.cpu_credit = shares as i64;
                }
                return Ok(());
            }
        }
        Err("Cgroup not found")
    }
}

pub mod memory {
    use crate::cgroups::namespace::table::CGROUP_TABLE;

    unsafe fn find_cgroup_index(cgroup_id: u32) -> Option<usize> {
        CGROUP_TABLE
            .iter()
            .position(|slot| slot.in_use && slot.id == cgroup_id)
    }

    /// Checks whether the root cgroup can accommodate `requested_bytes`.
    pub fn check_memory_limit(requested_bytes: u64) -> bool {
        // SAFETY: Slot 0 is statically initialized and callers serialize cgroup table access.
        unsafe {
            let root_cg = &CGROUP_TABLE[0];
            if root_cg.used_memory_bytes.saturating_add(requested_bytes) > root_cg.max_memory_bytes
            {
                keira_core::pr_warn!("cgroup", "memory limit exceeded for active task cgroup");
                false
            } else {
                true
            }
        }
    }

    /// Charges `bytes` against `cgroup_id` if it stays within `max_memory_bytes`.
    ///
    /// # Safety
    ///
    /// Callers must serialize access to `CGROUP_TABLE` and `TASKS`.
    pub unsafe fn charge_cgroup_memory(cgroup_id: u32, bytes: u64) -> Result<(), &'static str> {
        // SAFETY: Caller serializes `CGROUP_TABLE` access.
        let idx = find_cgroup_index(cgroup_id).ok_or("Cgroup not found")?;
        let slot = &mut CGROUP_TABLE[idx];
        let next = slot.used_memory_bytes.saturating_add(bytes);
        if next > slot.max_memory_bytes {
            keira_core::pr_warn!("cgroup", "memory limit exceeded for cgroup {}", slot.id);
            return Err("Cgroup memory limit exceeded");
        }
        slot.used_memory_bytes = next;
        Ok(())
    }

    /// Releases `bytes` from `cgroup_id` usage accounting.
    ///
    /// # Safety
    ///
    /// Callers must serialize access to `CGROUP_TABLE`.
    pub unsafe fn release_cgroup_memory(cgroup_id: u32, bytes: u64) {
        // SAFETY: Caller serializes `CGROUP_TABLE` access.
        if let Some(idx) = find_cgroup_index(cgroup_id) {
            let slot = &mut CGROUP_TABLE[idx];
            slot.used_memory_bytes = slot.used_memory_bytes.saturating_sub(bytes);
        }
    }

    /// Charges current task's cgroup and records the amount on the task for later release.
    ///
    /// # Safety
    ///
    /// Callers must ensure `CURRENT_TASK_IDX` is valid and serialize `TASKS`/`CGROUP_TABLE`.
    pub unsafe fn charge_current_task_memory(bytes: u64) -> Result<(), &'static str> {
        if bytes == 0 {
            return Ok(());
        }
        let idx = crate::scheduler::core::CURRENT_TASK_IDX;
        let cgroup_id = {
            let tasks = &*core::ptr::addr_of!(crate::scheduler::core::TASKS);
            let task = tasks
                .get(idx)
                .and_then(|slot| slot.as_ref())
                .ok_or("Current task not found")?;
            task.cgroup_id
        };
        charge_cgroup_memory(cgroup_id, bytes)?;
        let tasks = &mut *core::ptr::addr_of_mut!(crate::scheduler::core::TASKS);
        if let Some(ref mut task) = tasks[idx] {
            task.cgroup_charged_bytes = task.cgroup_charged_bytes.saturating_add(bytes);
        }
        Ok(())
    }

    /// Releases memory previously charged to the current task's cgroup.
    ///
    /// # Safety
    ///
    /// Callers must ensure `CURRENT_TASK_IDX` is valid and serialize `TASKS`/`CGROUP_TABLE`.
    pub unsafe fn release_current_task_memory(bytes: u64) {
        if bytes == 0 {
            return;
        }
        let idx = crate::scheduler::core::CURRENT_TASK_IDX;
        let tasks = &mut *core::ptr::addr_of_mut!(crate::scheduler::core::TASKS);
        if let Some(ref mut task) = tasks[idx] {
            let charged = task.cgroup_charged_bytes.min(bytes);
            let cgroup_id = task.cgroup_id;
            task.cgroup_charged_bytes = task.cgroup_charged_bytes.saturating_sub(charged);
            release_cgroup_memory(cgroup_id, charged);
        }
    }

    /// Releases all remaining memory and task count accounting for task `task_idx`.
    ///
    /// # Safety
    ///
    /// Callers must hold exclusive access to `TASKS` and `CGROUP_TABLE`.
    pub unsafe fn release_task_cgroup_accounting(task_idx: usize) {
        let (cgroup_id, charged, present) = {
            let tasks = &*core::ptr::addr_of!(crate::scheduler::core::TASKS);
            match tasks.get(task_idx).and_then(|slot| slot.as_ref()) {
                Some(task) => (task.cgroup_id, task.cgroup_charged_bytes, true),
                None => (0, 0, false),
            }
        };
        if !present {
            return;
        }
        release_cgroup_memory(cgroup_id, charged);
        // SAFETY: Caller serializes `CGROUP_TABLE` access.
        if let Some(idx) = find_cgroup_index(cgroup_id) {
            let slot = &mut CGROUP_TABLE[idx];
            slot.task_count = slot.task_count.saturating_sub(1);
        }
        let tasks = &mut *core::ptr::addr_of_mut!(crate::scheduler::core::TASKS);
        if let Some(ref mut task) = tasks[task_idx] {
            task.cgroup_charged_bytes = 0;
            task.cgroup_id = 0;
        }
    }

    /// Refills per-cgroup CPU credit proportional to configured shares.
    ///
    /// Each active cgroup with positive `max_cpu_shares` gains `max_cpu_shares` credit per
    /// scheduler tick, bounded by `MAX_CPU_CREDIT`. Cgroups with zero shares stay at zero credit.
    ///
    /// # Safety
    ///
    /// Callers must serialize access to `CGROUP_TABLE`.
    pub unsafe fn refill_cgroup_credits() {
        for slot in CGROUP_TABLE.iter_mut() {
            if slot.in_use && slot.max_cpu_shares > 0 {
                let next = slot
                    .cpu_credit
                    .saturating_add(slot.max_cpu_shares as i64)
                    .min(crate::cgroups::model::MAX_CPU_CREDIT);
                slot.cpu_credit = next;
            }
        }
        // Preserve relative credit differences while guaranteeing at least one runnable
        // cgroup crosses the positive-credit gate even under sustained overload.
        let mut max_runnable_credit: Option<i64> = None;
        let tasks = &*core::ptr::addr_of!(crate::scheduler::core::TASKS);
        for slot in CGROUP_TABLE.iter() {
            if !slot.in_use || slot.max_cpu_shares == 0 {
                continue;
            }
            let runnable = tasks.iter().flatten().any(|t| {
                t.cgroup_id == slot.id
                    && matches!(
                        t.state,
                        crate::types::TaskState::Ready | crate::types::TaskState::Running
                    )
            });
            if runnable {
                max_runnable_credit = Some(match max_runnable_credit {
                    Some(cur) if cur >= slot.cpu_credit => cur,
                    _ => slot.cpu_credit,
                });
            }
        }
        if let Some(max_c) = max_runnable_credit {
            if max_c <= 0 {
                let shift = 1i64.saturating_sub(max_c);
                for slot in CGROUP_TABLE.iter_mut() {
                    if slot.in_use && slot.max_cpu_shares > 0 {
                        slot.cpu_credit = slot.cpu_credit.saturating_add(shift);
                    }
                }
            }
        }
    }

    /// Charges one scheduler tick to cgroup `cgroup_id` by subtracting the total active share
    /// weight from its credit and incrementing its cumulative tick counter.
    ///
    /// # Safety
    ///
    /// Callers must serialize access to `CGROUP_TABLE`.
    pub unsafe fn charge_cgroup_cpu_tick(cgroup_id: u32) {
        // Charge the total share weight of cgroups that currently have runnable tasks so an
        // idle cgroup never drains a busy one and a lone busy group keeps zero net drift.
        let tasks = &*core::ptr::addr_of!(crate::scheduler::core::TASKS);
        let mut total_shares = 0i64;
        for slot in CGROUP_TABLE.iter() {
            if !slot.in_use || slot.max_cpu_shares == 0 {
                continue;
            }
            let runnable = tasks.iter().flatten().any(|t| {
                t.cgroup_id == slot.id
                    && matches!(
                        t.state,
                        crate::types::TaskState::Ready | crate::types::TaskState::Running
                    )
            });
            if runnable {
                total_shares = total_shares.saturating_add(slot.max_cpu_shares as i64);
            }
        }
        if total_shares <= 0 {
            total_shares = 1;
        }
        if let Some(idx) = find_cgroup_index(cgroup_id) {
            let floor = -crate::cgroups::model::MAX_CPU_CREDIT;
            let slot = &mut CGROUP_TABLE[idx];
            slot.cpu_ticks = slot.cpu_ticks.saturating_add(1);
            slot.cpu_credit = slot.cpu_credit.saturating_sub(total_shares).max(floor);
        }
    }

    /// Accounts one scheduler tick to the cgroup owning task `task_idx`.
    ///
    /// # Safety
    ///
    /// Callers must serialize access to `TASKS` and `CGROUP_TABLE`.
    pub unsafe fn account_task_cpu_tick(task_idx: usize) {
        let tasks = &*core::ptr::addr_of!(crate::scheduler::core::TASKS);
        let cgroup_id = match tasks.get(task_idx).and_then(|slot| slot.as_ref()) {
            Some(task) => task.cgroup_id,
            None => return,
        };
        // SAFETY: Caller serializes `CGROUP_TABLE` access.
        charge_cgroup_cpu_tick(cgroup_id);
    }

    /// Returns true when cgroup `cgroup_id` has positive shares and remaining CPU credit.
    pub fn cgroup_cpu_allowed(cgroup_id: u32) -> bool {
        // SAFETY: Table reads are bounded and slots are checked for active state.
        unsafe {
            match find_cgroup_index(cgroup_id) {
                Some(idx) => {
                    let slot = &CGROUP_TABLE[idx];
                    slot.max_cpu_shares > 0 && slot.cpu_credit > 0
                }
                None => false,
            }
        }
    }

    /// Charges `bytes` against `task_idx`'s cgroup and records usage on that task.
    ///
    /// # Safety
    ///
    /// Callers must serialize access to `TASKS` and `CGROUP_TABLE`.
    pub unsafe fn charge_task_memory(task_idx: usize, bytes: u64) -> Result<(), &'static str> {
        if bytes == 0 {
            return Ok(());
        }
        let tasks = &*core::ptr::addr_of!(crate::scheduler::core::TASKS);
        let cgroup_id = match tasks.get(task_idx).and_then(|slot| slot.as_ref()) {
            Some(task) => task.cgroup_id,
            None => return Err("Task not found"),
        };
        charge_cgroup_memory(cgroup_id, bytes)?;
        let tasks = &mut *core::ptr::addr_of_mut!(crate::scheduler::core::TASKS);
        if let Some(ref mut task) = tasks[task_idx] {
            task.cgroup_charged_bytes = task.cgroup_charged_bytes.saturating_add(bytes);
        }
        Ok(())
    }

    /// Clears runtime accounting counters while preserving configured limits and hierarchy.
    ///
    /// # Safety
    ///
    /// Callers must serialize access to `CGROUP_TABLE`.
    pub unsafe fn reset_cgroup_accounting() {
        for slot in CGROUP_TABLE.iter_mut() {
            if slot.in_use {
                slot.used_memory_bytes = 0;
                slot.task_count = 0;
                slot.cpu_ticks = 0;
                slot.cpu_credit = slot.max_cpu_shares as i64;
            }
        }
    }

    /// Increments task count for `cgroup_id` when a task joins that group.
    ///
    /// # Safety
    ///
    /// Callers must serialize access to `CGROUP_TABLE`.
    pub unsafe fn attach_task_to_cgroup(cgroup_id: u32) {
        // SAFETY: Caller serializes `CGROUP_TABLE` access.
        if let Some(idx) = find_cgroup_index(cgroup_id) {
            let slot = &mut CGROUP_TABLE[idx];
            slot.task_count = slot.task_count.saturating_add(1);
        }
    }
}

pub use self::limits::*;
pub use self::memory::*;

/// Formats the live cgroup hierarchy and resource telemetry for `/proc/cgroups`.
pub fn format_proc_cgroups(buf: &mut [u8]) -> usize {
    use crate::cgroups::namespace::table::CGROUP_TABLE;
    use core::fmt::Write;
    // SAFETY: ProcFS reads run while scheduler/cgroup table access is serialized.
    unsafe {
        let mut writer = keira_fs::proc::BufWriter::new(buf);
        let _ = writeln!(
            writer,
            "# cgroup id name tasks mem_used_kb mem_max_kb cpu_shares cpu_ticks cpu_credit"
        );
        for slot in CGROUP_TABLE.iter() {
            if slot.in_use {
                let used_kb = slot.used_memory_bytes / 1024;
                let max_kb = slot.max_memory_bytes / 1024;
                let _ = writeln!(
                    writer,
                    "{} {} {} {} {} {} {} {}",
                    slot.id,
                    slot.name_str(),
                    slot.task_count,
                    used_kb,
                    max_kb,
                    slot.max_cpu_shares,
                    slot.cpu_ticks,
                    slot.cpu_credit
                );
            }
        }
        writer.len()
    }
}
