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

//! Bare-metal Qualcomm Atheros `ath9k` PCIe IEEE 802.11n wireless LAN driver.

use crate::driver::{NetDevice, NetStats};
use crate::wifi::{eth_to_wifi_data, WifiState, WIFI_LOCK, WIFI_STATE};
use keira_io::bus::pci::{pci_read_config_u32, pci_write_config_u32};

/// Qualcomm Atheros PCI Vendor ID.
pub const ATHEROS_VENDOR_ID: u16 = 0x168C;

/// Supported `ath9k` PCIe Device IDs (AR9285, AR9287, AR9380, AR9485, AR9462, AR9565).
pub const ATH9K_DEVICE_IDS: [u16; 6] = [0x002B, 0x002E, 0x0030, 0x0032, 0x0034, 0x0036];

/// Atheros `ath9k` MMIO register offsets.
pub const AR_CR: usize = 0x0008;
pub const AR_TXDP: usize = 0x000C;
pub const AR_RXDP: usize = 0x000C;
pub const AR_ISR: usize = 0x0080;
pub const AR_IMR: usize = 0x00A0;
pub const AR_SREV: usize = 0x4020;
pub const AR_RC: usize = 0x4000;
pub const AR_STA_ID0: usize = 0x8000;
pub const AR_STA_ID1: usize = 0x8004;

/// Atheros `ath9k` PCIe wireless NIC descriptor.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Ath9kDevice {
    pub pci_bus: u8,
    pub pci_slot: u8,
    pub pci_func: u8,
    pub device_id: u16,
    pub mmio_base: u64,
    pub mac: [u8; 6],
    pub srev: u32,
    pub active: bool,
    pub rx_bytes: u64,
    pub rx_packets: u64,
    pub tx_bytes: u64,
    pub tx_packets: u64,
}

impl Ath9kDevice {
    /// Constructs an uninitialized `ath9k` device descriptor.
    pub const fn new() -> Self {
        Self {
            pci_bus: 0,
            pci_slot: 0,
            pci_func: 0,
            device_id: 0,
            mmio_base: 0,
            mac: [0x02, 0x00, 0x00, 0x90, 0x11, 0x01],
            srev: 0,
            active: false,
            rx_bytes: 0,
            rx_packets: 0,
            tx_bytes: 0,
            tx_packets: 0,
        }
    }

    /// Checks whether a PCI vendor/device ID pair is supported by `ath9k`.
    pub fn is_supported_pci_id(vendor_id: u16, device_id: u16) -> bool {
        vendor_id == ATHEROS_VENDOR_ID && ATH9K_DEVICE_IDS.contains(&device_id)
    }

    /// Reads a 32-bit `ath9k` MMIO register at `offset`.
    ///
    /// # Safety
    /// Caller must ensure `mmio_base` points to valid mapped BAR0 registers when nonzero.
    #[inline]
    unsafe fn read_reg(&self, offset: usize) -> u32 {
        if self.mmio_base == 0 {
            return 0;
        }
        core::ptr::read_volatile((self.mmio_base as usize + offset) as *const u32)
    }

    /// Writes `val` to a 32-bit `ath9k` MMIO register at `offset`.
    ///
    /// # Safety
    /// Caller must ensure `mmio_base` points to valid mapped BAR0 registers when nonzero.
    #[inline]
    unsafe fn write_reg(&self, offset: usize, val: u32) {
        if self.mmio_base == 0 {
            return;
        }
        core::ptr::write_volatile((self.mmio_base as usize + offset) as *mut u32, val);
    }
}

impl Default for Ath9kDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl NetDevice for Ath9kDevice {
    fn name(&self) -> &'static str {
        "wlan0"
    }

    fn mac_addr(&self) -> [u8; 6] {
        self.mac
    }

    fn transmit(&self, frame: &[u8]) -> Result<(), &'static str> {
        if !self.active {
            return Err("ath9k: wireless hardware not initialized");
        }
        let (bssid, seq, connected) = {
            let _g = WIFI_LOCK.lock();
            // SAFETY: `WIFI_LOCK` serializes all reads and writes to `WIFI_STATE`.
            unsafe {
                WIFI_STATE.tx_seq = WIFI_STATE.tx_seq.wrapping_add(1);
                (
                    WIFI_STATE.active_bssid,
                    WIFI_STATE.tx_seq,
                    WIFI_STATE.state == WifiState::Connected,
                )
            }
        };
        if !connected {
            return Err("ath9k: not associated with an access point");
        }
        let mut wifi_frame = [0u8; 2048];
        let _wlen = eth_to_wifi_data(frame, bssid, seq, &mut wifi_frame)
            .ok_or("ath9k: Ethernet to 802.11 encapsulation failed")?;
        Ok(())
    }

    fn poll_rx(&self, _out: &mut [u8]) -> Option<usize> {
        None
    }

    fn is_link_up(&self) -> bool {
        if !self.active {
            return false;
        }
        let _g = WIFI_LOCK.lock();
        // SAFETY: `WIFI_LOCK` serializes access to `WIFI_STATE`.
        unsafe { WIFI_STATE.state == WifiState::Connected }
    }

    fn stats(&self) -> NetStats {
        NetStats {
            rx_bytes: self.rx_bytes,
            rx_packets: self.rx_packets,
            tx_bytes: self.tx_bytes,
            tx_packets: self.tx_packets,
        }
    }
}

pub static mut ATH9K_DEVICE: Ath9kDevice = Ath9kDevice::new();

/// Probes the PCIe bus for a supported Atheros `ath9k` wireless adapter and initializes MMIO.
pub fn init() -> bool {
    // SAFETY: Called once during boot init in Ring 0 with `slot < 32` and valid BAR0 MMIO.
    unsafe {
        for bus in 0u8..8 {
            for slot in 0u8..32 {
                let id = pci_read_config_u32(bus, slot, 0, 0x00);
                let vendor_id = (id & 0xFFFF) as u16;
                let device_id = ((id >> 16) & 0xFFFF) as u16;
                if !Ath9kDevice::is_supported_pci_id(vendor_id, device_id) {
                    continue;
                }

                // Enable PCI Bus Mastering (bit 2) and Memory Space (bit 1)
                let cmd = pci_read_config_u32(bus, slot, 0, 0x04);
                pci_write_config_u32(bus, slot, 0, 0x04, cmd | 0x06);

                let bar0_lo = pci_read_config_u32(bus, slot, 0, 0x10);
                let is_64 = (bar0_lo & 0x06) == 0x04;
                let bar0_hi = if is_64 {
                    pci_read_config_u32(bus, slot, 0, 0x14)
                } else {
                    0
                };
                let mmio_base = ((bar0_hi as u64) << 32) | ((bar0_lo & !0xF) as u64);
                if mmio_base == 0 {
                    continue;
                }

                #[cfg(target_os = "none")]
                {
                    let bar_phys = mmio_base & !0xFFF;
                    let mmio_flags = keira_mem::vmm::PAGE_WRITABLE | keira_mem::vmm::PAGE_NO_CACHE;
                    for p in 0..32u64 {
                        let page_addr = bar_phys + (p * 4096);
                        if page_addr >= 0x4000_0000 {
                            let _ = keira_mem::vmm::map_page(page_addr, page_addr, mmio_flags);
                        }
                    }
                }

                ATH9K_DEVICE.pci_bus = bus;
                ATH9K_DEVICE.pci_slot = slot;
                ATH9K_DEVICE.pci_func = 0;
                ATH9K_DEVICE.device_id = device_id;
                ATH9K_DEVICE.mmio_base = mmio_base;

                // Soft-reset MAC and read silicon revision + station MAC address
                ATH9K_DEVICE.write_reg(AR_RC, 0x0000_0001);
                ATH9K_DEVICE.write_reg(AR_RC, 0x0000_0000);
                ATH9K_DEVICE.write_reg(AR_IMR, 0x0000_0000);
                ATH9K_DEVICE.srev = ATH9K_DEVICE.read_reg(AR_SREV);

                let sta0 = ATH9K_DEVICE.read_reg(AR_STA_ID0);
                let sta1 = ATH9K_DEVICE.read_reg(AR_STA_ID1);
                let mac = [
                    (sta0 & 0xFF) as u8,
                    ((sta0 >> 8) & 0xFF) as u8,
                    ((sta0 >> 16) & 0xFF) as u8,
                    ((sta0 >> 24) & 0xFF) as u8,
                    (sta1 & 0xFF) as u8,
                    ((sta1 >> 8) & 0xFF) as u8,
                ];
                if mac != [0; 6] && mac != [0xFF; 6] {
                    ATH9K_DEVICE.mac = mac;
                }
                ATH9K_DEVICE.active = true;

                let _g = WIFI_LOCK.lock();
                WIFI_STATE.hw_present = true;
                return true;
            }
        }
        false
    }
}
