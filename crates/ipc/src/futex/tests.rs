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

//! Unit tests for fast user-space mutexes (`futex`).

#[cfg(test)]
mod test {
    use crate::futex::*;

    #[test]
    fn test_futex_wait_wake_requeue_lifecycle() {
        // SAFETY: Test assumes serialized access to `FUTEX_TABLE` and futex telemetry counters.
        unsafe {
            futex_reset();
            let (_waits0, _wakes0, _requeues0, active0) = get_futex_stats();
            assert_eq!(active0, 0);

            assert_eq!(futex_wait(0x500000, 10, 2, 0xFFFFFFFF), Ok(0));
            assert_eq!(futex_wait(0x500000, 10, 3, 0xFFFFFFFF), Ok(0));
            assert_eq!(futex_wait(0x600000, 20, 4, 0xFFFFFFFF), Ok(0));

            let (_, _, _, active1) = get_futex_stats();
            assert_eq!(active1, 3);

            let req = futex_requeue(0x500000, 0x700000, 1).expect("Requeue failed");
            assert_eq!(req, 1);

            let woken = futex_wake(0x500000, 1, 0xFFFFFFFF).expect("Wake failed");
            assert_eq!(woken, 1);

            let woken2 = futex_wake(0x700000, 1, 0xFFFFFFFF).expect("Wake requeued failed");
            assert_eq!(woken2, 1);

            let woken3 = futex_wake(0x600000, 1, 0xFFFFFFFF).expect("Wake failed");
            assert_eq!(woken3, 1);

            let (_, _, _, active2) = get_futex_stats();
            assert_eq!(active2, 0);

            futex_reset();
        }
    }

    #[test]
    fn test_futex_wake_pids_and_dedup() {
        // SAFETY: Test assumes serialized access to `FUTEX_TABLE` and futex telemetry counters.
        unsafe {
            futex_reset();
            assert_eq!(futex_wait(0x800000, 1, 7, 0xFFFFFFFF), Ok(0));
            assert_eq!(futex_wait(0x800000, 1, 7, 0xFFFFFFFF), Ok(0));
            assert_eq!(futex_wait(0x800000, 1, 9, 0xFFFFFFFF), Ok(0));
            assert!(is_futex_waiting(0x800000, 7));
            assert!(is_futex_waiting(0x800000, 9));

            let (_, _, _, active) = get_futex_stats();
            assert_eq!(active, 2);

            let mut pids = [0u32; 4];
            let woken = futex_wake_pids(0x800000, 2, 0xFFFFFFFF, &mut pids).expect("Wake failed");
            assert_eq!(woken, 2);
            assert_eq!(&pids[..2], &[7, 9]);
            assert!(!is_futex_waiting(0x800000, 7));
            assert!(!is_futex_waiting(0x800000, 9));

            futex_reset();
        }
    }
}
