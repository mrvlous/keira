.. SPDX-License-Identifier: GPL-2.0-only

Dynamic Host Configuration Protocol (DHCP)
===========================================

Overview & Protocol Workflow
----------------------------

The in-kernel DHCP client in ``crates/net/src/dhcp/`` automates network interface IP addressing during early boot across four standard protocol states:

1. **DHCPDISCOVER**: Transmitted via UDP broadcast (destination ``255.255.255.255``, port 67) from source port 68, advertising the network adapter MAC address.
2. **DHCPOFFER**: Received from the DHCP server (or QEMU virtual gateway) proposing an IPv4 address, lease duration and gateway configuration.
3. **DHCPREQUEST**: Transmitted to confirm acceptance of the offered address configuration.
4. **DHCPACK**: Received to commit parameters, setting the local interface IP address, subnet netmask, default gateway and primary DNS nameserver.

Lease Tracking & Reconfiguration
--------------------------------

Assigned lease parameters are registered in the global routing FIB (Forwarding Information Base) and network device tables, enabling immediate socket communication and DNS domain name resolution.
