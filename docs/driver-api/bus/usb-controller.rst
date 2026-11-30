.. SPDX-License-Identifier: GPL-2.0-only

USB Host Controller Architecture
================================

Subsystem Overview
------------------

The USB subsystem in ``crates/io/src/usb/`` coordinates communication with external peripherals across Universal Serial Bus interfaces, supporting Host Controller Interface standards (UHCI, OHCI, EHCI and xHCI).

Enumeration & Transfer Descriptors
----------------------------------

1. **Root Hub Traversal**: Probes root hub ports for device attachment and electrical speed negotiation (Low Speed 1.5 Mbps, Full Speed 12 Mbps, High Speed 480 Mbps and SuperSpeed 5 Gbps).
2. **Device Descriptor Extraction**: Fetches standardized USB 18-byte Device Descriptors, identifying Vendor ID, Product ID, device class and default endpoint packet size.
3. **Transfer Ring Architecture**: Asynchronous transfers utilize Transfer Request Blocks (TRBs) scheduled on hardware ring buffers, handling control transfers, bulk endpoint transfers and interrupt-driven input reports (such as keyboards and mice).
