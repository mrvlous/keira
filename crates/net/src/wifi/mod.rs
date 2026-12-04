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

//! IEEE 802.11 wireless LAN MAC, MLME state machine and WPA2-PSK support.

pub mod eapol;
pub mod frame;
pub mod mlme;

#[cfg(test)]
mod tests;

pub use self::eapol::{derive_ptk, eapol_verify_mic, PairwiseTransientKey};
pub use self::frame::{
    build_probe_request, eth_to_wifi_data, parse_beacon_or_probe_resp, wifi_data_to_eth,
    ParsedBeacon, WifiMacHeader, ETHERTYPE_EAPOL, LLC_SNAP_PREFIX, WIFI_FC_FROMDS,
    WIFI_FC_PROTECTED, WIFI_FC_TODS, WIFI_FTYPE_CTL, WIFI_FTYPE_DATA, WIFI_FTYPE_MGMT,
    WIFI_STYPE_ASSOC_REQ, WIFI_STYPE_ASSOC_RESP, WIFI_STYPE_AUTH, WIFI_STYPE_BEACON,
    WIFI_STYPE_DATA, WIFI_STYPE_DEAUTH, WIFI_STYPE_PROBE_REQ, WIFI_STYPE_PROBE_RESP,
    WIFI_STYPE_QOS_DATA,
};
pub use self::mlme::{
    wifi_connect, wifi_disconnect, wifi_get_status, wifi_record_bss, wifi_start_scan, BssEntry,
    WifiMlmeState, WifiState, BSS_TABLE, MAX_BSS_ENTRIES, WIFI_LOCK, WIFI_STATE,
};

/// Formats live wireless interface metrics into Linux `/proc/net/wireless` format.
pub fn format_proc_wireless(buf: &mut [u8]) -> usize {
    use core::fmt::Write;
    struct SliceWriter<'a> {
        b: &'a mut [u8],
        o: usize,
    }
    impl<'a> Write for SliceWriter<'a> {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let bytes = s.as_bytes();
            let rem = self.b.len().saturating_sub(self.o);
            let n = rem.min(bytes.len());
            self.b[self.o..self.o + n].copy_from_slice(&bytes[..n]);
            self.o += n;
            Ok(())
        }
    }

    let (hw_present, state, _chan, rssi, _bss_count) = wifi_get_status();
    let mut writer = SliceWriter { b: buf, o: 0 };
    let _ = writeln!(
        writer,
        "Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE"
    );
    let _ = writeln!(
        writer,
        " face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22"
    );
    if hw_present {
        let link_q = if state == WifiState::Connected { 70 } else { 0 };
        let level = if state == WifiState::Connected {
            rssi as i32
        } else {
            -95
        };
        let _ = writeln!(
            writer,
            " wlan0: {:04}   {:>3}.  {:>4}.  -95.       0      0      0      0      0        0",
            state as u8, link_q, level
        );
    }
    writer.o
}
