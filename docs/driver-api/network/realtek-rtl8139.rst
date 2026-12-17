.. SPDX-License-Identifier: GPL-2.0-only

Realtek RTL8139 Fast Ethernet Driver
====================================

Architecture & Device Identification
------------------------------------

The Realtek RTL8139 network driver in ``crates/net/src/driver/rtl8139.rs`` targets 10/100 Mbps Fast Ethernet controllers matching ``RTL8139_VENDOR_ID`` (``0x10EC``) and ``RTL8139_DEVICE_ID`` (``0x8139``), tracking device state in ``Rtl8139Device`` (``io_base``, ``mac`` and ``active``).

Hardware Register Architecture (Reference)
------------------------------------------

``crates/net/src/driver/rtl8139.rs`` currently implements PCI device identification and descriptor tracking (``Rtl8139Device``) while active NIC I/O runs on Intel e1000. Full RTL8139 datapath hardware programming follows this I/O register layout:

* **MAC0-5 (``0x00 - 0x05``)**: 6-byte hardware Ethernet MAC address registers.
* **COMMAND (``0x37``)**: Reset (``0x10``), Receiver Enable (``0x08``) and Transmitter Enable (``0x04``) controls.
* **TSAD0 - TSAD3 (``0x20 - 0x2C``)**: Four transmit start address physical pointer registers.
* **RBSTART (``0x30``)**: Receive buffer starting physical frame address.
* **CAPR (``0x38``)**: Current address pointer for reading incoming frames.

Ring Buffer Transmission & Reception
------------------------------------

1. **Continuous Circular RX Buffer**: The receiver operates on a contiguous 8 KiB buffer plus a 2 KiB wrap-around margin. Packet headers record length, status flags and CRC integrity before data copying.
2. **Four-Slot TX Descriptors**: Outbound packets cycle through four round-robin descriptor slots (TSAD0 through TSAD3), allowing overlapping transmissions without blocking CPU pipelines.
