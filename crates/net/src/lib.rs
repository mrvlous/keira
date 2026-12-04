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

//! Network stack (Ethernet, ARP, IPv4, ICMP, UDP, DHCP, DNS, TCP, Sockets, TLS 1.3, Netfilter, eBPF and Loopback).

#![no_std]
#![allow(static_mut_refs)]

pub mod arp;
pub mod dhcp;
pub mod dns;
pub mod driver;
pub mod ethernet;
pub mod filter;
pub mod icmp;
pub mod ip;
pub mod socket;
pub mod tcp;
pub mod tls;
pub mod wifi;

#[cfg(test)]
mod tests;

pub use arp::table::{
    handle_arp_packet, lookup_mac, send_arp_announcement, update_arp_cache, ArpEntry, ARP_CACHE,
    ARP_CACHE_COUNT,
};
pub use dhcp::client::{dhcp_auto_configure, DhcpConfig, SYSTEM_DHCP};
pub use dns::resolver::{
    encode_qname, print_dns_cache, resolve_domain, DnsCacheEntry, DnsHeader, DNS_CACHE,
    DNS_CACHE_COUNT,
};
pub use driver::ath9k::{
    self as ath9k, init as ath9k_init, Ath9kDevice, ATH9K_DEVICE, ATH9K_DEVICE_IDS,
    ATHEROS_VENDOR_ID,
};
pub use driver::iwlwifi::{
    self as iwlwifi, init as iwlwifi_init, IwlDevice, INTEL_VENDOR_ID, IWLWIFI_DEVICE_IDS,
    IWL_DEVICE,
};
pub use driver::e1000::{
    self, init as e1000_init, receive_raw_frame, transmit_raw_frame, E1000RxDesc, E1000TxDesc,
    BYTES_RECEIVED, BYTES_SENT, E1000_FOUND, E1000_IO_BASE, E1000_MAC, E1000_MEM_BASE,
    PACKETS_RECEIVED, PACKETS_SENT,
};
pub use driver::format_proc_dev;
pub use driver::iwlwifi::{
    self as iwlwifi, init as iwlwifi_init, IwlDevice, INTEL_VENDOR_ID, IWLWIFI_DEVICE_IDS,
    IWL_DEVICE,
};
pub use driver::loopback::{
    get_loopback_stats, is_loopback_addr, is_loopback_str, reset_loopback_stats,
    send_loopback_ping, transmit_loopback_packet, LOOPBACK_BYTES, LOOPBACK_IP, LOOPBACK_MAC,
    LOOPBACK_MTU, LOOPBACK_NAME, LOOPBACK_NETMASK, LOOPBACK_RX_PACKETS, LOOPBACK_TX_PACKETS,
};
pub use driver::rtl8139::{self as rtl8139, Rtl8139Device, RTL8139_DEVICE_ID, RTL8139_VENDOR_ID};
pub use driver::virtio_net::{
    self as virtio_net, VirtioNetDevice, VIRTIO_NET_DEVICE_ID, VIRTIO_NET_VENDOR_ID,
};
pub use ethernet::frame::{EthernetHeader, ETHERTYPE_ARP, ETHERTYPE_IPV4, ETHERTYPE_IPV6};
pub use filter as netfilter;
pub use filter::bpf::{
    bpf_run_filter, bpf_verify, get_maps as bpf_get_maps, get_programs as bpf_get_programs,
    get_status as bpf_get_status, map_delete as bpf_map_delete, map_lookup as bpf_map_lookup,
    map_update as bpf_map_update, BpfMap, BpfMapType, BpfProgType, BpfProgram, BpfStatus,
};
pub use filter::firewall::{
    add_rule, bpf_filter_packet, delete_rule, filter_ipv4_frame, filter_packet, flush_rules,
    format_conntrack_stat, format_iptables_rules, print_firewall_status, sys_netfilter,
    BpfInstruction, ConnTrackEntry, FirewallRule, NETFILTER_CMD_ADD_RULE, NETFILTER_CMD_DEL_RULE,
    NETFILTER_CMD_FLUSH, NETFILTER_CMD_STATUS, NETFILTER_CMD_TOGGLE, NETFILTER_ENABLED,
    PACKETS_DROPPED, PACKETS_INSPECTED,
};
pub use icmp::ping::send_ping;
pub use ip::ipv4::{
    add_route, del_route, format_proc_route, get_routes, ip_checksum, lookup_route,
    parse_ipv4_addr, Ipv4Header, RouteEntry, IPPROTO_ICMP, IPPROTO_TCP, IPPROTO_UDP, MAX_ROUTES,
    ROUTING_TABLE, RTF_GATEWAY, RTF_HOST, RTF_UP,
};
pub use socket::sock::{
    close_socket, connect_socket, create_socket, format_proc_raw, format_proc_sockstat,
    format_proc_tcp, format_proc_udp, is_socket_nonblocking, queue_rx_data, recv_socket,
    send_socket, set_socket_nonblocking, socket_is_readable, socket_is_writable,
    socket_table_reset, upgrade_socket_tls, validate_socket_port, TcpSocket, AF_INET, AF_INET6,
    AF_UNIX, AF_UNSPEC, NEXT_SOCKET_ID, SOCKET_TABLE, SOCK_DGRAM, SOCK_RAW, SOCK_STREAM,
};
pub use tcp::{
    parse_tcp_payload, tcp_checksum, tcp_send_and_receive, TcpHeader, TcpState, TCP_FLAG_ACK,
    TCP_FLAG_FIN, TCP_FLAG_PSH, TCP_FLAG_RST, TCP_FLAG_SYN,
};
pub use tls::native::{
    tls_attach_tcp, tls_close_slot, tls_connect, tls_recv_slot, tls_send_slot, TlsSession,
    TlsState, TLS_AES_128_GCM_SHA256, TLS_CONTENT_APPLICATION_DATA, TLS_CONTENT_HANDSHAKE,
    TLS_VERSION_12, TLS_VERSION_13,
};
