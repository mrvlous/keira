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

//! IEEE 802.11 MAC frame codec and RFC 1042 LLC/SNAP Ethernet bridge.

/// IEEE 802.11 Frame Types (2-bit `type` field in Frame Control).
pub const WIFI_FTYPE_MGMT: u8 = 0x00;
pub const WIFI_FTYPE_CTL: u8 = 0x01;
pub const WIFI_FTYPE_DATA: u8 = 0x02;

/// IEEE 802.11 Management Subtypes.
pub const WIFI_STYPE_ASSOC_REQ: u8 = 0x00;
pub const WIFI_STYPE_ASSOC_RESP: u8 = 0x01;
pub const WIFI_STYPE_PROBE_REQ: u8 = 0x04;
pub const WIFI_STYPE_PROBE_RESP: u8 = 0x05;
pub const WIFI_STYPE_BEACON: u8 = 0x08;
pub const WIFI_STYPE_DISASSOC: u8 = 0x0A;
pub const WIFI_STYPE_AUTH: u8 = 0x0B;
pub const WIFI_STYPE_DEAUTH: u8 = 0x0C;

/// IEEE 802.11 Data Subtypes.
pub const WIFI_STYPE_DATA: u8 = 0x00;
pub const WIFI_STYPE_QOS_DATA: u8 = 0x08;

/// Frame Control flags (byte 1).
pub const WIFI_FC_TODS: u8 = 1 << 0;
pub const WIFI_FC_FROMDS: u8 = 1 << 1;
pub const WIFI_FC_PROTECTED: u8 = 1 << 6;

/// EtherType for IEEE 802.1X EAPOL authentication frames.
pub const ETHERTYPE_EAPOL: u16 = 0x888E;

/// RFC 1042 LLC/SNAP header prefix (`DSAP=0xAA, SSAP=0xAA, Ctrl=0x03, OUI=00:00:00`).
pub const LLC_SNAP_PREFIX: [u8; 6] = [0xAA, 0xAA, 0x03, 0x00, 0x00, 0x00];

/// Parsed 24-byte IEEE 802.11 3-address MAC header.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WifiMacHeader {
    pub frame_type: u8,
    pub frame_subtype: u8,
    pub flags: u8,
    pub duration_id: u16,
    pub addr1: [u8; 6],
    pub addr2: [u8; 6],
    pub addr3: [u8; 6],
    pub seq_ctrl: u16,
}

impl WifiMacHeader {
    /// Parses a 24-byte IEEE 802.11 MAC header from `raw`.
    pub fn parse(raw: &[u8]) -> Option<Self> {
        if raw.len() < 24 {
            return None;
        }
        let fc0 = raw[0];
        let fc1 = raw[1];
        Some(Self {
            frame_type: (fc0 >> 2) & 0x03,
            frame_subtype: (fc0 >> 4) & 0x0F,
            flags: fc1,
            duration_id: u16::from_le_bytes([raw[2], raw[3]]),
            addr1: [raw[4], raw[5], raw[6], raw[7], raw[8], raw[9]],
            addr2: [raw[10], raw[11], raw[12], raw[13], raw[14], raw[15]],
            addr3: [raw[16], raw[17], raw[18], raw[19], raw[20], raw[21]],
            seq_ctrl: u16::from_le_bytes([raw[22], raw[23]]),
        })
    }

    /// Serializes this 24-byte header into `out`.
    pub fn encode(&self, out: &mut [u8]) -> Option<usize> {
        if out.len() < 24 {
            return None;
        }
        out[0] = ((self.frame_subtype & 0x0F) << 4) | ((self.frame_type & 0x03) << 2);
        out[1] = self.flags;
        out[2..4].copy_from_slice(&self.duration_id.to_le_bytes());
        out[4..10].copy_from_slice(&self.addr1);
        out[10..16].copy_from_slice(&self.addr2);
        out[16..22].copy_from_slice(&self.addr3);
        out[22..24].copy_from_slice(&self.seq_ctrl.to_le_bytes());
        Some(24)
    }
}

/// Decapsulates an IEEE 802.11 Data frame with LLC/SNAP into an Ethernet II frame.
///
/// Returns the total length of the synthesized Ethernet II frame written to `eth_out`.
pub fn wifi_data_to_eth(raw_80211: &[u8], eth_out: &mut [u8]) -> Option<usize> {
    let hdr = WifiMacHeader::parse(raw_80211)?;
    if hdr.frame_type != WIFI_FTYPE_DATA {
        return None;
    }

    let mut hdr_len = 24;
    if (hdr.frame_subtype & WIFI_STYPE_QOS_DATA) != 0 {
        hdr_len += 2;
    }
    if raw_80211.len() < hdr_len + 8 {
        return None;
    }

    let snap = &raw_80211[hdr_len..hdr_len + 8];
    if snap[..6] != LLC_SNAP_PREFIX {
        return None;
    }
    let ethertype = &snap[6..8];
    let payload = &raw_80211[hdr_len + 8..];

    let total_eth = 14 + payload.len();
    if eth_out.len() < total_eth {
        return None;
    }

    let (dst_mac, src_mac) = match (
        (hdr.flags & WIFI_FC_TODS) != 0,
        (hdr.flags & WIFI_FC_FROMDS) != 0,
    ) {
        (false, true) => (hdr.addr1, hdr.addr3),
        (true, false) => (hdr.addr3, hdr.addr2),
        (false, false) => (hdr.addr1, hdr.addr2),
        (true, true) => return None,
    };

    eth_out[0..6].copy_from_slice(&dst_mac);
    eth_out[6..12].copy_from_slice(&src_mac);
    eth_out[12..14].copy_from_slice(ethertype);
    eth_out[14..total_eth].copy_from_slice(payload);
    Some(total_eth)
}

/// Encapsulates an Ethernet II frame into an IEEE 802.11 Data frame (ToDS=1) with LLC/SNAP.
pub fn eth_to_wifi_data(
    eth_frame: &[u8],
    bssid: [u8; 6],
    seq_num: u16,
    wifi_out: &mut [u8],
) -> Option<usize> {
    if eth_frame.len() < 14 {
        return None;
    }
    let mut dst_mac = [0u8; 6];
    let mut src_mac = [0u8; 6];
    dst_mac.copy_from_slice(&eth_frame[0..6]);
    src_mac.copy_from_slice(&eth_frame[6..12]);
    let ethertype = &eth_frame[12..14];
    let payload = &eth_frame[14..];

    let total = 24 + 8 + payload.len();
    if wifi_out.len() < total {
        return None;
    }

    let hdr = WifiMacHeader {
        frame_type: WIFI_FTYPE_DATA,
        frame_subtype: WIFI_STYPE_DATA,
        flags: WIFI_FC_TODS,
        duration_id: 0,
        addr1: bssid,
        addr2: src_mac,
        addr3: dst_mac,
        seq_ctrl: (seq_num & 0x0FFF) << 4,
    };
    hdr.encode(&mut wifi_out[..24])?;
    wifi_out[24..30].copy_from_slice(&LLC_SNAP_PREFIX);
    wifi_out[30..32].copy_from_slice(ethertype);
    wifi_out[32..total].copy_from_slice(payload);
    Some(total)
}

/// Builds an IEEE 802.11 Probe Request management frame for `ssid` (empty = wildcard).
pub fn build_probe_request(
    src_mac: [u8; 6],
    ssid: &[u8],
    seq_num: u16,
    out: &mut [u8],
) -> Option<usize> {
    let ssid_len = ssid.len().min(32);
    let total = 24 + 2 + ssid_len + 6;
    if out.len() < total {
        return None;
    }
    let hdr = WifiMacHeader {
        frame_type: WIFI_FTYPE_MGMT,
        frame_subtype: WIFI_STYPE_PROBE_REQ,
        flags: 0,
        duration_id: 0,
        addr1: [0xFF; 6],
        addr2: src_mac,
        addr3: [0xFF; 6],
        seq_ctrl: (seq_num & 0x0FFF) << 4,
    };
    hdr.encode(&mut out[..24])?;
    out[24] = 0x00; // IE: SSID
    out[25] = ssid_len as u8;
    out[26..26 + ssid_len].copy_from_slice(&ssid[..ssid_len]);
    let rate_off = 26 + ssid_len;
    out[rate_off..rate_off + 6].copy_from_slice(&[0x01, 0x04, 0x82, 0x84, 0x8B, 0x96]);
    Some(total)
}

/// Parsed metadata from an IEEE 802.11 Beacon or Probe Response frame.
#[derive(Copy, Clone, Debug)]
pub struct ParsedBeacon {
    pub bssid: [u8; 6],
    pub ssid: [u8; 32],
    pub ssid_len: usize,
    pub channel: u8,
    pub has_rsn: bool,
}

/// Parses an IEEE 802.11 Beacon or Probe Response frame (24B MAC header + 12B fixed fields + IEs).
pub fn parse_beacon_or_probe_resp(raw: &[u8]) -> Option<ParsedBeacon> {
    let hdr = WifiMacHeader::parse(raw)?;
    if hdr.frame_type != WIFI_FTYPE_MGMT
        || (hdr.frame_subtype != WIFI_STYPE_BEACON && hdr.frame_subtype != WIFI_STYPE_PROBE_RESP)
    {
        return None;
    }
    if raw.len() < 36 {
        return None;
    }

    let mut beacon = ParsedBeacon {
        bssid: hdr.addr3,
        ssid: [0u8; 32],
        ssid_len: 0,
        channel: 1,
        has_rsn: false,
    };

    let mut pos = 36;
    while pos + 2 <= raw.len() {
        let ie_id = raw[pos];
        let ie_len = raw[pos + 1] as usize;
        pos += 2;
        if pos + ie_len > raw.len() {
            break;
        }
        let ie_data = &raw[pos..pos + ie_len];
        match ie_id {
            0 if ie_len <= 32 => {
                beacon.ssid[..ie_len].copy_from_slice(ie_data);
                beacon.ssid_len = ie_len;
            }
            3 if ie_len >= 1 => {
                beacon.channel = ie_data[0];
            }
            48 => {
                beacon.has_rsn = true;
            }
            _ => {}
        }
        pos += ie_len;
    }

    Some(beacon)
}
