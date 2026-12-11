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

//! Futex wake and requeue engine.

pub mod requeue {
    use crate::futex::hash::table::{
        FUTEX_LOCK, FUTEX_TABLE, TOTAL_FUTEX_REQUEUES, TOTAL_FUTEX_WAKES,
    };

    /// Wakes up to `count` waiters matching `uaddr` and `bitset` in `FUTEX_TABLE`,
    /// recording woken PIDs into `out_pids` and returning the total woken count.
    ///
    /// # Safety
    ///
    /// Callers must ensure exclusive access to `FUTEX_TABLE` and `TOTAL_FUTEX_WAKES` with no
    /// concurrent accesses or outstanding references for the duration of the call.
    pub unsafe fn futex_wake_pids(
        uaddr: usize,
        count: u32,
        bitset: u32,
        out_pids: &mut [u32],
    ) -> Result<u32, &'static str> {
        if count == 0 {
            return Ok(0);
        }
        let _guard = FUTEX_LOCK.lock();
        let mut woken = 0u32;
        let mask = if bitset == 0 { 0xFFFFFFFF } else { bitset };

        for slot in FUTEX_TABLE.iter_mut() {
            if slot.in_use && slot.uaddr == uaddr && (slot.bitset & mask) != 0 {
                if (woken as usize) < out_pids.len() {
                    out_pids[woken as usize] = slot.pid;
                }
                slot.in_use = false;
                woken += 1;
                TOTAL_FUTEX_WAKES += 1;
                if woken >= count {
                    break;
                }
            }
        }
        Ok(woken)
    }

    /// Wakes up to `count` waiters matching `uaddr` and `bitset` in `FUTEX_TABLE`.
    ///
    /// # Safety
    ///
    /// Callers must ensure exclusive access to `FUTEX_TABLE` and `TOTAL_FUTEX_WAKES` with no
    /// concurrent accesses or outstanding references for the duration of the call.
    pub unsafe fn futex_wake(uaddr: usize, count: u32, bitset: u32) -> Result<u32, &'static str> {
        futex_wake_pids(uaddr, count, bitset, &mut [])
    }

    /// Requeues up to `count` waiters from `uaddr` to `uaddr2` in `FUTEX_TABLE`.
    ///
    /// # Safety
    ///
    /// Callers must ensure exclusive access to `FUTEX_TABLE` and `TOTAL_FUTEX_REQUEUES` with no
    /// concurrent accesses or outstanding references for the duration of the call.
    pub unsafe fn futex_requeue(
        uaddr: usize,
        uaddr2: usize,
        count: u32,
    ) -> Result<u32, &'static str> {
        if count == 0 {
            return Ok(0);
        }
        let _guard = FUTEX_LOCK.lock();
        let mut requeued = 0u32;

        for slot in FUTEX_TABLE.iter_mut() {
            if slot.in_use && slot.uaddr == uaddr {
                slot.uaddr = uaddr2;
                requeued += 1;
                TOTAL_FUTEX_REQUEUES += 1;
                if requeued >= count {
                    break;
                }
            }
        }
        Ok(requeued)
    }
}

pub use self::requeue::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_futex_wake_count_zero_returns_zero() {
        let mut woken = [0u32; 4];
        // SAFETY: Unit test runs single-threaded with `--test-threads=1` and `count == 0`.
        let res = unsafe { futex_wake_pids(0x1000, 0, u32::MAX, &mut woken) };
        assert_eq!(res, Ok(0));
    }
}
