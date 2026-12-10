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

//! IEEE 802.11 MLME connection state machine and BSS scan cache.

use keira_core::sync::{IrqSpinLock, LockRank};

/// Maximum number of discovered Basic Service Sets retained in the scan table.
pub const MAX_BSS_ENTRIES: usize = 32;

/// IEEE 802.11 MLME association lifecycle states.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum WifiState {
    Disconnected = 0,
    Scanning = 1,
    Authenticating = 2,
    Associating = 3,
    FourWayHandshake = 4,
    Connected = 5,
}

/// Discovered wireless Access Point (BSS) entry.
#[derive(Copy, Clone, Debug)]
pub struct BssEntry {
    pub valid: bool,
    pub bssid: [u8; 6],
    pub ssid: [u8; 32],
    pub ssid_len: usize,
    pub channel: u8,
    pub rssi_dbm: i8,
    pub wpa2_rsn: bool,
}

impl BssEntry {
    pub const fn empty() -> Self {
        Self {
            valid: false,
            bssid: [0u8; 6],
            ssid: [0u8; 32],
            ssid_len: 0,
            channel: 0,
            rssi_dbm: -100,
            wpa2_rsn: false,
        }
    }
}

/// Global MLME wireless interface runtime state.
pub struct WifiMlmeState {
    pub hw_present: bool,
    pub iface_name: &'static str,
    pub state: WifiState,
    pub channel: u8,
    pub rssi_dbm: i8,
    pub active_bssid: [u8; 6],
    pub active_ssid: [u8; 32],
    pub active_ssid_len: usize,
    pub pmk: [u8; 32],
    pub has_pmk: bool,
    pub tx_seq: u16,
}

impl WifiMlmeState {
    pub const fn new() -> Self {
        Self {
            hw_present: false,
            iface_name: "wlan0",
            state: WifiState::Disconnected,
            channel: 1,
            rssi_dbm: -95,
            active_bssid: [0u8; 6],
            active_ssid: [0u8; 32],
            active_ssid_len: 0,
            pmk: [0u8; 32],
            has_pmk: false,
            tx_seq: 0,
        }
    }
}

impl Default for WifiMlmeState {
    fn default() -> Self {
        Self::new()
    }
}

pub static WIFI_LOCK: IrqSpinLock = IrqSpinLock::with_rank(LockRank::None);
pub static mut BSS_TABLE: [BssEntry; MAX_BSS_ENTRIES] = [BssEntry::empty(); MAX_BSS_ENTRIES];
pub static mut WIFI_STATE: WifiMlmeState = WifiMlmeState::new();

/// Clears all discovered BSS entries and transitions to scanning mode.
pub fn wifi_start_scan() {
    let _guard = WIFI_LOCK.lock();
    // SAFETY: `WIFI_LOCK` grants exclusive access to `BSS_TABLE` and `WIFI_STATE`.
    unsafe {
        for slot in BSS_TABLE.iter_mut() {
            *slot = BssEntry::empty();
        }
        WIFI_STATE.state = WifiState::Scanning;
    }
}

/// Records or updates a discovered AP in `BSS_TABLE`.
pub fn wifi_record_bss(bssid: [u8; 6], ssid: &[u8], channel: u8, rssi_dbm: i8, wpa2_rsn: bool) {
    let _guard = WIFI_LOCK.lock();
    let slen = ssid.len().min(32);
    // SAFETY: `WIFI_LOCK` serializes `BSS_TABLE` writes and `slen <= 32` bounds SSID slices.
    unsafe {
        for slot in BSS_TABLE.iter_mut() {
            if slot.valid && slot.bssid == bssid {
                slot.ssid[..slen].copy_from_slice(&ssid[..slen]);
                slot.ssid_len = slen;
                slot.channel = channel;
                slot.rssi_dbm = rssi_dbm;
                slot.wpa2_rsn = wpa2_rsn;
                return;
            }
        }
        for slot in BSS_TABLE.iter_mut() {
            if !slot.valid {
                slot.valid = true;
                slot.bssid = bssid;
                slot.ssid[..slen].copy_from_slice(&ssid[..slen]);
                slot.ssid_len = slen;
                slot.channel = channel;
                slot.rssi_dbm = rssi_dbm;
                slot.wpa2_rsn = wpa2_rsn;
                return;
            }
        }
    }
}

/// Initiates association with `ssid`, deriving the WPA2-PSK PMK if `passphrase` is provided.
pub fn wifi_connect(ssid: &str, passphrase: Option<&str>) -> Result<(), &'static str> {
    if ssid.is_empty() || ssid.len() > 32 {
        return Err("Invalid SSID length");
    }
    let _guard = WIFI_LOCK.lock();
    // SAFETY: `WIFI_LOCK` serializes `BSS_TABLE` and `WIFI_STATE` with bounded SSID slices.
    unsafe {
        let mut target: Option<BssEntry> = None;
        for slot in BSS_TABLE.iter() {
            if slot.valid
                && slot.ssid_len == ssid.len()
                && &slot.ssid[..slot.ssid_len] == ssid.as_bytes()
            {
                target = Some(*slot);
                break;
            }
        }

        let bss = target.ok_or("SSID not found in scan table")?;
        WIFI_STATE.active_bssid = bss.bssid;
        WIFI_STATE.active_ssid[..bss.ssid_len].copy_from_slice(&bss.ssid[..bss.ssid_len]);
        WIFI_STATE.active_ssid_len = bss.ssid_len;
        WIFI_STATE.channel = bss.channel;
        WIFI_STATE.rssi_dbm = bss.rssi_dbm;

        if let Some(psk) = passphrase {
            if psk.len() < 8 || psk.len() > 63 {
                return Err("WPA2 passphrase must be 8..=63 bytes");
            }
            WIFI_STATE.pmk = keira_crypto::pbkdf2_hmac_sha1_pmk(psk.as_bytes(), ssid.as_bytes());
            WIFI_STATE.has_pmk = true;
        } else {
            WIFI_STATE.pmk = [0u8; 32];
            WIFI_STATE.has_pmk = false;
        }

        WIFI_STATE.state = WifiState::Authenticating;
        Ok(())
    }
}

/// Disconnects from the active BSS and resets MLME state.
pub fn wifi_disconnect() {
    let _guard = WIFI_LOCK.lock();
    // SAFETY: `WIFI_LOCK` grants exclusive access to `WIFI_STATE`.
    unsafe {
        WIFI_STATE.state = WifiState::Disconnected;
        WIFI_STATE.active_bssid = [0u8; 6];
        WIFI_STATE.active_ssid_len = 0;
        WIFI_STATE.pmk = [0u8; 32];
        WIFI_STATE.has_pmk = false;
    }
}

/// Returns `(hw_present, state, channel, rssi_dbm, bss_count)` telemetry snapshot.
pub fn wifi_get_status() -> (bool, WifiState, u8, i8, usize) {
    let _guard = WIFI_LOCK.lock();
    // SAFETY: `WIFI_LOCK` serializes reads of `BSS_TABLE` and `WIFI_STATE`.
    unsafe {
        let count = BSS_TABLE.iter().filter(|b| b.valid).count();
        (
            WIFI_STATE.hw_present,
            WIFI_STATE.state,
            WIFI_STATE.channel,
            WIFI_STATE.rssi_dbm,
            count,
        )
    }
}
