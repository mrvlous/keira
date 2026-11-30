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

When outgoing IPv4 packets target addresses within the ``127.0.0.0/8`` CIDR block, the routing table directs the frame to the loopback device. Rather than queueing for DMA, the loopback driver loops the packet buffer directly into the kernel's network input queue (``net_rx_queue``). This allows local TCP and UDP services (such as HTTP test servers and IPC daemons) to achieve maximum memory-bandwidth transfer speeds with zero network stack latency.
