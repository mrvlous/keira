.. SPDX-License-Identifier: GPL-2.0-only

Address Resolution Protocol (ARP)
=================================

Subsystem Overview
------------------

The Address Resolution Protocol (ARP) engine in ``crates/net/src/arp/`` translates 32-bit logical IPv4 addresses into 48-bit physical Ethernet MAC addresses on local subnets.

ARP Packet Header Format
------------------------

Each ARP message comprises 28 contiguous bytes following the 14-byte Ethernet header:

.. list-table::
   :header-rows: 1
   :widths: 20 15 65

   * - Field
     - Length
     - Value & Semantic Meaning
   * - Hardware Type (HTYPE)
     - 2 bytes
     - ``0x0001`` (Ethernet 10/100/1000 Mbps).
   * - Protocol Type (PTYPE)
     - 2 bytes
     - ``0x0800`` (IPv4 internet protocol).
   * - Hardware Address Length
     - 1 byte
     - ``0x06`` (6 octets for 48-bit MAC addresses).
   * - Protocol Address Length
     - 1 byte
     - ``0x04`` (4 octets for 32-bit IPv4 addresses).
   * - Operation (OPER)
     - 2 bytes
     - ``0x0001`` (ARP Request) or ``0x0002`` (ARP Reply).
   * - Sender Hardware Address
     - 6 bytes
     - Physical MAC address of the transmitting node.
   * - Sender Protocol Address
     - 4 bytes
     - IPv4 address of the transmitting node.
   * - Target Hardware Address
     - 6 bytes
     - MAC address of target (zeroed in requests).
   * - Target Protocol Address
     - 4 bytes
     - Queried destination IPv4 address.

ARP Cache Management & Table Eviction
-------------------------------------

Resolved MAC addresses are stored in a fixed-size kernel ``ARP_CACHE`` table of 16 ``ArpEntry`` slots in ``crates/net/src/arp/cache.rs``. When an IPv4 address is already cached, its MAC entry is updated in place; when the table is full, new entries overwrite slots in round-robin order using ``ARP_CACHE_COUNT % 16``.
