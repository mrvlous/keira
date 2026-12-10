.. SPDX-License-Identifier: GPL-2.0-only

Virtual Loopback Network Interface (lo)
=======================================

Subsystem Overview
------------------

The loopback interface in ``crates/net/src/driver/loopback.rs`` provides high-speed, local inter-process network streaming within the kernel. It operates without hardware controllers or physical transmission medium.

Interface Addressing & Routing
------------------------------

* **Assigned IPv4 Address**: ``127.0.0.1``
* **IPv4 Subnet Mask**: ``255.0.0.0`` (/8 loopback network range)
* **Maximum Transmission Unit (MTU)**: 65,536 bytes (64 KiB)
* **Hardware MAC Address**: Zeroed dummy identifier (``00:00:00:00:00:00``)

Instantaneous Packet Reflection
-------------------------------

When outgoing IPv4 packets target addresses within the ``127.0.0.0/8`` CIDR block (checked via ``is_loopback_addr`` and ``is_loopback_str``), the routing path directs the frame to the ``lo`` device. Rather than queueing for hardware DMA, ``transmit_loopback_packet`` and ``send_loopback_ping`` reflect the payload directly in memory and update ``LOOPBACK_TX_PACKETS``, ``LOOPBACK_RX_PACKETS`` and ``LOOPBACK_BYTES`` (retrieved via ``get_loopback_stats``).
