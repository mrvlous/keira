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

//! Unit tests for virtual memory swap allocation and deactivation lifecycle.

use super::*;

static SWAP_TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

static mut TEST_SWAP_STORE: [[u8; 4096]; 2] = [[0u8; 4096]; 2];

fn test_swap_read(slot: usize, buf: &mut [u8; 4096]) -> Result<(), &'static str> {
    if slot >= 2 {
        return Err("Invalid slot");
    }
    // SAFETY: Single-threaded unit test holds `SWAP_TEST_MUTEX`.
    unsafe {
        *buf = TEST_SWAP_STORE[slot];
    }
    Ok(())
}

fn test_swap_write(slot: usize, data: &[u8; 4096]) -> Result<(), &'static str> {
    if slot >= 2 {
        return Err("Invalid slot");
    }
    // SAFETY: Single-threaded unit test holds `SWAP_TEST_MUTEX`.
    unsafe {
        TEST_SWAP_STORE[slot] = *data;
    }
    Ok(())
}

#[test]
fn test_swap_backend_page_roundtrip() {
    let _lock = SWAP_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    clear_swap_backend();
    assert!(!has_backend());
    // SAFETY: Test owns swap backend registration under the swap test mutex.
    unsafe {
        register_swap_backend(test_swap_read, test_swap_write, 2);
    }
    assert!(has_backend());
    assert!(swapon("/dev/swap", 0).is_ok());
    let stats = swap_stats();
    assert_eq!(stats.total_pages, 2);

    let mut page = [0u8; 4096];
    for (i, b) in page.iter_mut().enumerate() {
        *b = (i % 251) as u8;
    }
    let slot = alloc_swap_slot().expect("slot allocated");
    assert!(write_swap_page(slot, &page).is_ok());
    let mut read_back = [0u8; 4096];
    assert!(read_swap_page(slot, &mut read_back).is_ok());
    assert_eq!(page, read_back);
    assert!(swapoff(None).is_err());
    assert!(free_swap_slot(slot).is_ok());
    assert!(swapoff(None).is_ok());
    clear_swap_backend();
}

#[test]
fn test_swap_lifecycle_and_allocation() {
    let _lock = SWAP_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    clear_swap_backend();
    let _ = swapoff(None);
    assert!(!is_active());
    assert_eq!(alloc_swap_slot(), None);

    assert!(swapon("/dev/sda2", 0).is_ok());
    assert!(is_active());

    let stats = swap_stats();
    assert_eq!(stats.total_pages, MAX_SWAP_SLOTS as u64);
    assert_eq!(stats.used_pages, 0);
    assert_eq!(stats.free_pages, MAX_SWAP_SLOTS as u64);

    let s0 = alloc_swap_slot().expect("slot 0");
    let s1 = alloc_swap_slot().expect("slot 1");
    let s2 = alloc_swap_slot().expect("slot 2");

    assert_eq!(s0, 0);
    assert_eq!(s1, 1);
    assert_eq!(s2, 2);

    let stats_after = swap_stats();
    assert_eq!(stats_after.used_pages, 3);
    assert_eq!(stats_after.free_pages, (MAX_SWAP_SLOTS - 3) as u64);

    assert!(free_swap_slot(s1).is_ok());
    assert!(free_swap_slot(s1).is_err());

    let s1_reuse = alloc_swap_slot().expect("reuse slot 1");
    assert_eq!(s1_reuse, 1);

    assert!(free_swap_slot(s0).is_ok());
    assert!(free_swap_slot(s1_reuse).is_ok());
    assert!(free_swap_slot(s2).is_ok());

    assert!(swapoff(None).is_ok());
    assert!(!is_active());
    assert!(free_swap_slot(0).is_err());
}
