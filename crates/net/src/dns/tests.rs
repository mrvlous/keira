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

//! Unit tests for DNS header, QNAME encoding and localhost resolution.

use super::*;

#[test]
fn test_dns_header_size() {
    assert_eq!(core::mem::size_of::<DnsHeader>(), 12);
}

#[test]
fn test_dns_qname_encoding() {
    let mut buf = [0u8; 64];
    let len = encode_qname("keira.org", &mut buf).expect("Encoding failed");
    assert_eq!(&buf[..len], b"\x05keira\x03org\x00");
}

#[test]
fn test_resolve_localhost() {
    // SAFETY: `"localhost"` resolves statically without NIC I/O or `DNS_CACHE` mutation.
    unsafe {
        let res = resolve_domain("localhost");
        assert_eq!(res, Ok([127, 0, 0, 1]));
    }
}

#[test]
fn test_parse_dns_a_response_cname_and_a() {
    #[rustfmt::skip]
    let pkt: &[u8] = &[
        0x41, 0x05, 0x81, 0x80, 0x00, 0x01, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00,
        // Question: api.ipify.org, QTYPE=A, QCLASS=IN
        0x03, b'a', b'p', b'i', 0x05, b'i', b'p', b'i', b'f', b'y', 0x03, b'o', b'r', b'g', 0x00,
        0x00, 0x01, 0x00, 0x01,
        // Answer 1: CNAME (pointer 0xC00C, 2-byte rdata pointer)
        0xC0, 0x0C, 0x00, 0x05, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x02, 0xC0, 0x10,
        // Answer 2: A record -> 104.26.13.205
        0xC0, 0x10, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x04, 104, 26, 13, 205,
    ];
    assert_eq!(
        client::parse_dns_a_response(pkt, 0x4105),
        Some([104, 26, 13, 205])
    );
    assert_eq!(client::parse_dns_a_response(pkt, 0x9999), None);
}
