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

//! System-level diagnostic and telemetry ProcFS nodes.

pub mod aslr;
pub mod buddyinfo;
pub mod cgroups;
pub mod cpuinfo;
pub mod daemons;
pub mod hooks;
pub mod iptables_names;
pub mod iptables_rules;
pub mod kallsyms;
pub mod loadavg;
pub mod meminfo;
pub mod modules;
pub mod mounts;
pub mod netarp;
pub mod netdev;
pub mod netraw;
pub mod netroute;
pub mod nettcp;
pub mod netudp;
pub mod netunix;
pub mod nf_conntrack;
pub mod partitions;
pub mod slabinfo;
pub mod sockstat;
pub mod uptime;
pub mod version;
pub mod vmstat;
pub mod waitqueue;
pub mod workqueues;

pub use self::aslr::read_randomize_va_space;
pub use self::buddyinfo::read_buddyinfo;
pub use self::cgroups::read_cgroups;
pub use self::cpuinfo::read_cpuinfo;
pub use self::daemons::read_daemons;
pub use self::hooks::*;
pub use self::iptables_names::read_ip_tables_names;
pub use self::iptables_rules::read_ip_tables_rules;
pub use self::kallsyms::read_kallsyms;
pub use self::loadavg::{read_cmdline, read_loadavg};
pub use self::meminfo::read_meminfo;
pub use self::modules::read_modules;
pub use self::mounts::read_mounts;
pub use self::netarp::read_net_arp;
pub use self::netdev::{read_net_dev, read_net_wireless};
pub use self::netraw::read_net_raw;
pub use self::netroute::read_net_route;
pub use self::nettcp::read_net_tcp;
pub use self::netudp::read_net_udp;
pub use self::netunix::read_net_unix;
pub use self::nf_conntrack::read_nf_conntrack_stat;
pub use self::partitions::read_partitions;
pub use self::slabinfo::read_slabinfo;
pub use self::sockstat::read_sockstat;
pub use self::uptime::read_uptime;
pub use self::version::read_version;
pub use self::vmstat::read_vmstat;
pub use self::waitqueue::read_waitqueue;
pub use self::workqueues::read_workqueues;
