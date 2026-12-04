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

//! Unit tests for IEEE 802.11 MAC framing, MLME scan/connect and WPA2 EAPOL key derivation.

use super::*;

#[test]
fn test_wifi_eth_llc_snap_roundtrip() {
    let bssid = [0xAA, 0xBB, 0xCC, 0x11, 0x22, 0x33];
    let src_mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0x01];
    let dst_mac = [0x02, 0x00, 0x00, 0x00, 0x00, 0x02];

    let mut eth_in = [0u8; 24];
    eth_in[0..6].copy_from_slice(&dst_mac);
    eth_in[6..12].copy_from_slice(&src_mac);
    eth_in[12..14].copy_from_slice(&0x0800u16.to_be_bytes());
    eth_in[14..24].copy_from_slice(b"KEIRA_WIFI");

    let mut wifi_buf = [0u8; 128];
    let wifi_len = eth_to_wifi_data(&eth_in, bssid, 7, &mut wifi_buf).expect("encap failed");
    assert_eq!(wifi_len, 24 + 8 + 10);

    let mut eth_out = [0u8; 128];
    let eth_len = wifi_data_to_eth(&wifi_buf[..wifi_len], &mut eth_out).expect("decap failed");
    assert_eq!(eth_len, eth_in.len());
    assert_eq!(&eth_out[..eth_len], &eth_in);
}

#[test]
fn test_wifi_beacon_parse_and_mlme_connect() {
    wifi_start_scan();
    let bssid = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60];
    let mut beacon = [0u8; 64];
    let hdr = WifiMacHeader {
        frame_type: WIFI_FTYPE_MGMT,
        frame_subtype: WIFI_STYPE_BEACON,
        flags: 0,
        duration_id: 0,
        addr1: [0xFF; 6],
        addr2: bssid,
        addr3: bssid,
        seq_ctrl: 0,
    };
    hdr.encode(&mut beacon[..24]).unwrap();
    // IEs at offset 36: SSID="KeiraAP" (id=0, len=7), Channel=6 (id=3, len=1), RSN (id=48, len=2)
    beacon[36] = 0;
    beacon[37] = 7;
    beacon[38..45].copy_from_slice(b"KeiraAP");
    beacon[45] = 3;
    beacon[46] = 1;
    beacon[47] = 6;
    beacon[48] = 48;
    beacon[49] = 2;

    let parsed = parse_beacon_or_probe_resp(&beacon[..52]).expect("beacon parse failed");
    assert_eq!(&parsed.ssid[..parsed.ssid_len], b"KeiraAP");
    assert_eq!(parsed.channel, 6);
    assert!(parsed.has_rsn);

    wifi_record_bss(
        parsed.bssid,
        &parsed.ssid[..parsed.ssid_len],
        parsed.channel,
        -48,
        parsed.has_rsn,
    );
    assert!(wifi_connect("KeiraAP", Some("supersecret123")).is_ok());

    let (_, state, chan, rssi, count) = wifi_get_status();
    assert_eq!(state, WifiState::Authenticating);
    assert_eq!(chan, 6);
    assert_eq!(rssi, -48);
    assert_eq!(count, 1);

    wifi_disconnect();
    assert_eq!(wifi_get_status().1, WifiState::Disconnected);
}

#[test]
fn test_eapol_ptk_and_proc_wireless_format() {
    let pmk = keira_crypto::pbkdf2_hmac_sha1_pmk(b"password", b"IEEE");
    let aa = [0xAA; 6];
    let spa = [0xBB; 6];
    let anonce = [0x11; 32];
    let snonce = [0x22; 32];
    let ptk1 = derive_ptk(&pmk, &aa, &spa, &anonce, &snonce);
    let ptk2 = derive_ptk(&pmk, &spa, &aa, &snonce, &anonce);
    assert_eq!(ptk1, ptk2);

    let mut proc_buf = [0u8; 512];
    let n = format_proc_wireless(&mut proc_buf);
    let s = core::str::from_utf8(&proc_buf[..n]).unwrap();
    assert!(s.contains("Inter-| sta-|   Quality"));
}
