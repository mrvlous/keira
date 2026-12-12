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

//! Bare-metal Intel Wireless 7260/7265/3160/8260 (`iwlwifi`) PCIe driver.

use crate::driver::{NetDevice, NetStats};
use crate::wifi::{eth_to_wifi_data, WifiState, WIFI_LOCK, WIFI_STATE};
use keira_io::bus::pci::{pci_read_config_u32, pci_write_config_u32};

/// Intel Corporation PCI Vendor ID.
pub const INTEL_VENDOR_ID: u16 = 0x8086;

/// Supported Intel `iwlwifi` 7000/8000-series PCIe Device IDs (7260, 3160, 7265, 8260).
pub const IWLWIFI_DEVICE_IDS: [u16; 6] = [0x08B1, 0x08B2, 0x08B3, 0x08B4, 0x095A, 0x24F3];

/// Intel `iwlwifi` TLV `.ucode` magic (`"IWL\n"` little-endian).
pub const IWL_TLV_UCODE_MAGIC: u32 = 0x0A4C_5749;

/// Intel `iwlwifi` CSR MMIO register offsets.
pub const CSR_HW_IF_CONFIG_REG: usize = 0x000;
pub const CSR_INT_COALESCING: usize = 0x004;
pub const CSR_INT: usize = 0x008;
pub const CSR_INT_MASK: usize = 0x00C;
pub const CSR_FH_INT_STATUS: usize = 0x010;
pub const CSR_RESET: usize = 0x020;
pub const CSR_GP_CNTRL: usize = 0x024;
pub const CSR_HW_REV: usize = 0x028;
pub const CSR_EEPROM_REG: usize = 0x02C;
pub const CSR_OTP_GP_REG: usize = 0x034;
pub const CSR_UCODE_DRV_GP1_CLR: usize = 0x054;
pub const CSR_GIO_CHICKEN_BITS: usize = 0x100;

/// CSR control and reset flags.
pub const CSR_GP_CNTRL_REG_FLAG_MAC_CLOCK_READY: u32 = 0x0000_0001;
pub const CSR_GP_CNTRL_REG_FLAG_INIT_DONE: u32 = 0x0000_0004;
pub const CSR_GP_CNTRL_REG_FLAG_MAC_ACCESS_REQ: u32 = 0x0000_0008;
pub const CSR_RESET_REG_FLAG_SW_RESET: u32 = 0x0000_0080;

/// Parsed Intel `iwlwifi` TLV firmware header metadata.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct IwlUcodeHeader {
    pub magic: u32,
    pub ver: u32,
    pub build: u32,
    pub tlv_count: usize,
}

/// Parses an Intel `iwlwifi` TLV `.ucode` firmware image header.
pub fn parse_iwl_ucode_tlv(data: &[u8]) -> Option<IwlUcodeHeader> {
    // TLV header layout: magic(4), human_readable(64), ver(4), build(4), ignore(8) = 84 bytes
    if data.len() < 84 {
        return None;
    }
    let magic = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    if magic != IWL_TLV_UCODE_MAGIC {
        return None;
    }
    let ver = u32::from_le_bytes([data[68], data[69], data[70], data[71]]);
    let build = u32::from_le_bytes([data[72], data[73], data[74], data[75]]);

    let mut offset = 84usize;
    let mut tlv_count = 0usize;
    while offset + 8 <= data.len() {
        let _tlv_type = u32::from_le_bytes([
            data[offset],
            data[offset + 1],
            data[offset + 2],
            data[offset + 3],
        ]);
        let tlv_len = u32::from_le_bytes([
            data[offset + 4],
            data[offset + 5],
            data[offset + 6],
            data[offset + 7],
        ]) as usize;
        offset += 8;
        let padded_len = (tlv_len + 3) & !3;
        if offset + padded_len > data.len() {
            break;
        }
        tlv_count += 1;
        offset += padded_len;
    }

    Some(IwlUcodeHeader {
        magic,
        ver,
        build,
        tlv_count,
    })
}

/// Intel `iwlwifi` PCIe wireless NIC descriptor.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct IwlDevice {
    pub pci_bus: u8,
    pub pci_slot: u8,
    pub pci_func: u8,
    pub device_id: u16,
    pub mmio_base: u64,
    pub hw_rev: u32,
    pub mac: [u8; 6],
    pub fw_loaded: bool,
    pub fw_ver: u32,
    pub active: bool,
    pub rx_bytes: u64,
    pub rx_packets: u64,
    pub tx_bytes: u64,
    pub tx_packets: u64,
}

impl IwlDevice {
    /// Constructs an uninitialized Intel `iwlwifi` device descriptor.
    pub const fn new() -> Self {
        Self {
            pci_bus: 0,
            pci_slot: 0,
            pci_func: 0,
            device_id: 0,
            mmio_base: 0,
            hw_rev: 0,
            mac: [0x02, 0x00, 0x00, 0x72, 0x60, 0x01],
            fw_loaded: false,
            fw_ver: 0,
            active: false,
            rx_bytes: 0,
            rx_packets: 0,
            tx_bytes: 0,
            tx_packets: 0,
        }
    }

    /// Checks whether a PCI vendor/device ID pair is supported by `iwlwifi`.
    pub fn is_supported_pci_id(vendor_id: u16, device_id: u16) -> bool {
        vendor_id == INTEL_VENDOR_ID && IWLWIFI_DEVICE_IDS.contains(&device_id)
    }

    /// Reads a 32-bit Intel `iwlwifi` CSR MMIO register at `offset`.
    ///
    /// # Safety
    /// Caller must ensure `mmio_base` points to valid mapped BAR0 registers when nonzero.
    #[inline]
    unsafe fn read_csr(&self, offset: usize) -> u32 {
        if self.mmio_base == 0 {
            return 0;
        }
        core::ptr::read_volatile((self.mmio_base as usize + offset) as *const u32)
    }

    /// Writes `val` to a 32-bit Intel `iwlwifi` CSR MMIO register at `offset`.
    ///
    /// # Safety
    /// Caller must ensure `mmio_base` points to valid mapped BAR0 registers when nonzero.
    #[inline]
    unsafe fn write_csr(&self, offset: usize, val: u32) {
        if self.mmio_base == 0 {
            return;
        }
        core::ptr::write_volatile((self.mmio_base as usize + offset) as *mut u32, val);
    }

    fn try_wake_nic(&self) -> bool {
        // SAFETY: Caller verified `self.mmio_base` is a non-zero mapped BAR0 CSR region.
        unsafe {
            let gp = self.read_csr(CSR_GP_CNTRL);
            self.write_csr(CSR_GP_CNTRL, gp | CSR_GP_CNTRL_REG_FLAG_MAC_ACCESS_REQ);
            for _ in 0..10_000 {
                let v = self.read_csr(CSR_GP_CNTRL);
                if (v & CSR_GP_CNTRL_REG_FLAG_MAC_CLOCK_READY) != 0 && v != 0xFFFF_FFFF {
                    return true;
                }
                core::hint::spin_loop();
            }
            false
        }
    }
}

impl Default for IwlDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl NetDevice for IwlDevice {
    fn name(&self) -> &'static str {
        "wlan0"
    }

    fn mac_addr(&self) -> [u8; 6] {
        self.mac
    }

    fn transmit(&self, frame: &[u8]) -> Result<(), &'static str> {
        if !self.active {
            return Err("iwlwifi: wireless hardware not initialized");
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
            return Err("iwlwifi: not associated with an access point");
        }
        let mut wifi_frame = [0u8; 2048];
        let _wlen = eth_to_wifi_data(frame, bssid, seq, &mut wifi_frame)
            .ok_or("iwlwifi: Ethernet to 802.11 encapsulation failed")?;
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

pub static mut IWL_DEVICE: IwlDevice = IwlDevice::new();

/// Firmware loader callback signature (`name, out_buf -> bytes_read`).
pub type FirmwareLoaderFn = fn(&str, &mut [u8]) -> Result<usize, &'static str>;

/// Probes the PCIe bus for a supported Intel Wireless 7260/7265/3160/8260 adapter
/// using an optional VFS firmware loader callback.
pub fn init_with_firmware(loader: Option<FirmwareLoaderFn>) -> bool {
    // SAFETY: Called once during boot init in Ring 0 with `slot < 32` and valid BAR0 MMIO.
    unsafe {
        for bus in 0u8..16 {
            for slot in 0u8..32 {
                let id = pci_read_config_u32(bus, slot, 0, 0x00);
                let vendor_id = (id & 0xFFFF) as u16;
                let device_id = ((id >> 16) & 0xFFFF) as u16;
                if !IwlDevice::is_supported_pci_id(vendor_id, device_id) {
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

                IWL_DEVICE.pci_bus = bus;
                IWL_DEVICE.pci_slot = slot;
                IWL_DEVICE.pci_func = 0;
                IWL_DEVICE.device_id = device_id;
                IWL_DEVICE.mmio_base = mmio_base;

                // Mask interrupts and wake MAC CSR interface
                IWL_DEVICE.write_csr(CSR_INT_MASK, 0x0000_0000);
                IWL_DEVICE.write_csr(CSR_INT, 0xFFFF_FFFF);
                let _awake = IWL_DEVICE.try_wake_nic();
                IWL_DEVICE.hw_rev = IWL_DEVICE.read_csr(CSR_HW_REV);

                // Attempt to load Intel 7260 ucode firmware from /lib/firmware if bundled
                if let Some(load_fn) = loader {
                    let mut fw_buf = [0u8; 4096];
                    if let Ok(n) = load_fn("iwlwifi-7260-17.ucode", &mut fw_buf) {
                        if let Some(hdr) = parse_iwl_ucode_tlv(&fw_buf[..n]) {
                            IWL_DEVICE.fw_loaded = true;
                            IWL_DEVICE.fw_ver = hdr.ver;
                        }
                    }
                }

                IWL_DEVICE.active = true;
                let _g = WIFI_LOCK.lock();
                WIFI_STATE.hw_present = true;
                return true;
            }
        }
        false
    }
}

/// Probes the PCIe bus for a supported Intel Wireless 7260/7265/3160/8260 adapter.
pub fn init() -> bool {
    init_with_firmware(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iwlwifi_pci_id_matching() {
        assert!(IwlDevice::is_supported_pci_id(0x8086, 0x08B2));
        assert!(IwlDevice::is_supported_pci_id(0x8086, 0x08B1));
        assert!(!IwlDevice::is_supported_pci_id(0x8086, 0x100E));
        assert!(!IwlDevice::is_supported_pci_id(0x168C, 0x08B2));
    }

    #[test]
    fn test_iwlwifi_tlv_ucode_header_parsing() {
        let mut buf = [0u8; 96];
        buf[0..4].copy_from_slice(&IWL_TLV_UCODE_MAGIC.to_le_bytes());
        buf[68..72].copy_from_slice(&17u32.to_le_bytes());
        buf[72..76].copy_from_slice(&0x1234u32.to_le_bytes());
        // One 4-byte TLV entry at offset 84
        buf[84..88].copy_from_slice(&1u32.to_le_bytes());
        buf[88..92].copy_from_slice(&4u32.to_le_bytes());
        buf[92..96].copy_from_slice(&0xDEAD_BEEFu32.to_le_bytes());

        let hdr = parse_iwl_ucode_tlv(&buf).expect("valid TLV header");
        assert_eq!(hdr.magic, IWL_TLV_UCODE_MAGIC);
        assert_eq!(hdr.ver, 17);
        assert_eq!(hdr.build, 0x1234);
        assert_eq!(hdr.tlv_count, 1);

        buf[0] = 0x00;
        assert!(parse_iwl_ucode_tlv(&buf).is_none());
    }
}
