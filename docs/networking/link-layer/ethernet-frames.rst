.. SPDX-License-Identifier: GPL-2.0-only

Ethernet Frame Framing & Link Layer Dispatch
============================================

Frame Architecture & Dimensions
-------------------------------

Keira implements IEEE 802.3 Ethernet framing in ``crates/net/src/ethernet/``. Every network packet traversing physical or virtual Ethernet adapters begins with a 14-byte MAC header:

* **Destination MAC (6 bytes)**: Target network adapter hardware address or broadcast address (``FF:FF:FF:FF:FF:FF``).
* **Source MAC (6 bytes)**: Hardware address of the transmitting local network interface.
* **EtherType (2 bytes)**: Upper-layer payload identifier:

  * ``0x0800``: Internet Protocol version 4 (IPv4).
  * ``0x0806``: Address Resolution Protocol (ARP).

Sizing Limits & Frame Padding
-----------------------------

* **Maximum Transmission Unit (MTU)**: 1500 payload bytes (1514 bytes total including the MAC header).
* **Minimum Frame Size**: 64 bytes on the physical wire. Payloads smaller than 46 bytes are zero-padded before submission to the network controller DMA transmit ring.
