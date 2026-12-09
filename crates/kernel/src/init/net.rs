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

//! Network interface card discovery and network stack bringup.

use keira_net::driver::{ath9k, e1000, iwlwifi};

/// Initialize PCI network controller and configure network stack protocols.
///
/// # Safety
/// Caller guarantees PCI bus scanning has completed.
pub unsafe fn init_network() {
    keira_fs::proc::register_unix_net_hook(Some(keira_net::socket::format_proc_unix));
    keira_fs::proc::register_wireless_net_hook(Some(keira_net::wifi::format_proc_wireless));

    let ath9k_ok = ath9k::init();
    if ath9k_ok {
        let dev_id = (*core::ptr::addr_of!(ath9k::ATH9K_DEVICE)).device_id;
        keira_core::pr_info!(
            "ath9k",
            "Qualcomm Atheros PCIe IEEE 802.11n Wi-Fi NIC initialized (dev={:#06x})",
            dev_id
        );
    }

    let iwl_ok = iwlwifi::init_with_firmware(Some(keira_fs::request_firmware));
    if iwl_ok {
        let dev = &*core::ptr::addr_of!(iwlwifi::IWL_DEVICE);
        keira_core::pr_info!(
            "iwlwifi",
            "Intel Wireless PCIe Wi-Fi NIC initialized (dev={:#06x}, fw_loaded={})",
            dev.device_id,
            dev.fw_loaded
        );
    }

    let e1000_ok = e1000::init();
    if e1000_ok {
        keira_core::pr_info!("e1000", "Intel 82540EM Gigabit Ethernet NIC initialized");
    }

    if e1000_ok || ath9k_ok || iwl_ok {
        keira_core::pr_info!(
            "net",
            "network stack active (Ethernet/ARP/IPv4/ICMP/TCP/UDP)"
        );
        keira_fs::proc::register_net_hooks(keira_fs::proc::NetProcHooks {
            route: Some(keira_net::ip::ipv4::format_proc_route),
            arp: Some(keira_net::arp::format_proc_arp),
            dev: Some(keira_net::driver::format_proc_dev),
            tcp: Some(keira_net::socket::format_proc_tcp),
            udp: Some(keira_net::socket::format_proc_udp),
            raw: Some(keira_net::socket::format_proc_raw),
            iptables: Some(keira_net::filter::format_iptables_rules),
            conntrack: Some(keira_net::filter::format_conntrack_stat),
            sockstat: Some(keira_net::socket::format_proc_sockstat),
        });
    }
}

pub mod driver {
    pub use super::init_network;
}
