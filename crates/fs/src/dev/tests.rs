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

//! Unit tests for character device nodes.

use super::*;

#[test]
fn test_char_device_existence() {
    assert!(char::exists("null"));
    assert!(char::exists("zero"));
    assert!(char::exists("random"));
    assert!(char::exists("urandom"));
    assert!(char::exists("tty"));
    assert!(char::exists("ptmx"));
    assert!(!char::exists("nonexistent"));
}

#[test]
fn test_null_and_zero_devices() {
    let mut buf = [0xFFu8; 16];
    // SAFETY: `buf` is a valid mutable byte slice and `"null"` needs no hardware initialization.
    let n = unsafe { read_dev_node("null", &mut buf) }.expect("read null");
    assert_eq!(n, 0);

    // SAFETY: `buf` is a valid mutable byte slice and `"zero"` needs no hardware initialization.
    let n = unsafe { read_dev_node("zero", &mut buf) }.expect("read zero");
    assert_eq!(n, 16);
    assert_eq!(buf, [0u8; 16]);

    // SAFETY: The input byte slice is valid and `"null"` discards writes without touching hardware.
    let nw = unsafe { write_dev_node("null", b"hello") }.expect("write null");
    assert_eq!(nw, 5);

    // SAFETY: The input byte slice is valid and `"zero"` discards writes without touching hardware.
    let nw = unsafe { write_dev_node("zero", b"hello") }.expect("write zero");
    assert_eq!(nw, 5);
}

#[test]
fn test_random_device() {
    let mut buf = [0u8; 32];
    // SAFETY: `buf` is a valid mutable byte slice and CPU entropy reads work in host tests.
    let n = unsafe { read_dev_node("random", &mut buf) }.expect("read random");
    assert_eq!(n, 32);

    // SAFETY: The input byte slice is valid and `"random"` writes return its length without mutating state.
    let nw = unsafe { write_dev_node("random", b"seed") }.expect("write random");
    assert_eq!(nw, 4);
}
