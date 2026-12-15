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

//! Unit tests for TCP flags and ephemeral port allocator.

use super::stream::build_tcp_frame;
use super::*;

#[test]
fn test_tcp_flags_constants() {
    assert_eq!(TCP_FLAG_FIN, 0x01);
    assert_eq!(TCP_FLAG_SYN, 0x02);
    assert_eq!(TCP_FLAG_RST, 0x04);
    assert_eq!(TCP_FLAG_PSH, 0x08);
    assert_eq!(TCP_FLAG_ACK, 0x10);
}

#[test]
fn test_get_next_src_port() {
    let p1 = get_next_src_port();
    let p2 = get_next_src_port();
    assert!(p1 >= 49152);
    assert_ne!(p1, p2);
}

#[test]
fn test_parse_tcp_payload_rejects_short_data_offset() {
    let mut frame = [0u8; 60];
    frame[12] = 0x08;
    frame[13] = 0x00;
    frame[14] = 0x45;
    frame[16..18].copy_from_slice(&46u16.to_be_bytes());
    frame[23] = 0x06;
    frame[30..34].copy_from_slice(&[10, 0, 2, 15]);
    frame[46] = 0x10; // invalid TCP data offset = 1 (4 bytes < 20)
    assert!(parse_tcp_payload(&frame).is_none());
}

#[test]
fn test_build_tcp_frame_clamps_oversized_payload() {
    let mut out = [0u8; 1518];
    let big = [0xAAu8; 2000];
    // SAFETY: Single-threaded test execution ensures `E1000_MAC` is not concurrently mutated.
    let frame_len =
        unsafe { build_tcp_frame([1, 1, 1, 1], 80, 50000, 1, 1, TCP_FLAG_ACK, &big, &mut out) };
    assert_eq!(frame_len, 1518);
}
