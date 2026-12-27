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

    // Install a v1 swap header in backend page 0 declaring one usable swap page.
    // SAFETY: Single-threaded unit test holds `SWAP_TEST_MUTEX`.
    unsafe {
        TEST_SWAP_STORE[0] = [0u8; 4096];
        TEST_SWAP_STORE[0][1028..1032].copy_from_slice(&1u32.to_le_bytes());
        TEST_SWAP_STORE[0][4086..4096].copy_from_slice(super::SWAP_MAGIC_V1);
    }
    assert!(swapon("/dev/swap", 0).is_ok());
    let stats = swap_stats();
    assert_eq!(stats.total_pages, 1);

    let mut page = [0u8; 4096];
    for (i, b) in page.iter_mut().enumerate() {
        *b = (i % 251) as u8;
    }
    let slot = alloc_swap_slot().expect("slot allocated");
    assert_eq!(slot, 0);
    assert!(write_swap_page(slot, &page).is_ok());
    // Slot 0 must be stored in backend page 1, leaving the header page untouched.
    // SAFETY: Single-threaded unit test holds `SWAP_TEST_MUTEX`.
    unsafe {
        assert_eq!(&TEST_SWAP_STORE[1][..], &page[..]);
        assert_eq!(&TEST_SWAP_STORE[0][4086..4096], super::SWAP_MAGIC_V1);
    }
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

#[test]
fn test_swapon_rejects_missing_or_invalid_header() {
    let _lock = SWAP_TEST_MUTEX.lock().unwrap_or_else(|e| e.into_inner());
    clear_swap_backend();
    let _ = swapoff(None);
    // SAFETY: Single-threaded unit test holds `SWAP_TEST_MUTEX`.
    unsafe {
        TEST_SWAP_STORE = [[0u8; 4096]; 2];
        register_swap_backend(test_swap_read, test_swap_write, 2);
    }
    assert_eq!(
        swapon("/dev/swap", 0),
        Err("Swap: missing SWAPSPACE2 signature header")
    );
    assert!(!is_active());

    // Bad signature with a valid-looking last_page still fails validation.
    // SAFETY: Single-threaded unit test holds `SWAP_TEST_MUTEX`.
    unsafe {
        TEST_SWAP_STORE[0][1028..1032].copy_from_slice(&1u32.to_le_bytes());
        TEST_SWAP_STORE[0][4086..4096].copy_from_slice(b"SWAPSPACE1");
    }
    assert_eq!(
        swapon("/dev/swap", 0),
        Err("Swap: missing SWAPSPACE2 signature header")
    );
    assert!(!is_active());

    // Signature present but zero declared pages is rejected.
    // SAFETY: Single-threaded unit test holds `SWAP_TEST_MUTEX`.
    unsafe {
        TEST_SWAP_STORE[0][1028..1032].copy_from_slice(&0u32.to_le_bytes());
        TEST_SWAP_STORE[0][4086..4096].copy_from_slice(super::SWAP_MAGIC_V1);
    }
    assert_eq!(
        swapon("/dev/swap", 0),
        Err("Swap: header declares zero usable pages")
    );
    assert!(!is_active());

    // A valid header finally enables swap with one usable slot.
    // SAFETY: Single-threaded unit test holds `SWAP_TEST_MUTEX`.
    unsafe {
        TEST_SWAP_STORE[0][1028..1032].copy_from_slice(&1u32.to_le_bytes());
    }
    assert!(swapon("/dev/swap", 0).is_ok());
    assert_eq!(swap_stats().total_pages, 1);
    assert!(swapoff(None).is_ok());
    clear_swap_backend();
}
