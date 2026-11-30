.. SPDX-License-Identifier: GPL-2.0-only

Intel 82540EM Gigabit Ethernet Driver (e1000)
=============================================

Hardware Architecture & Overview
--------------------------------

The Intel e1000 network driver (implemented in ``crates/net/src/driver/e1000.rs``) supports the Intel 82540EM Gigabit Ethernet controller (PCI Device ID ``0x8086:0x100E``). It serves as the primary hardware network adapter in Keira for physical network communication and QEMU networking.

Device Configuration & MMIO Control
-----------------------------------

During PCI bus scanning, the driver extracts the 32-bit Base Address Register (BAR0) pointing to the controller's memory-mapped I/O (MMIO) register space:

* **CTRL (``0x0000``)**: Device control register; triggers software reset and configures link auto-negotiation.
* **STATUS (``0x0008``)**: Device status register indicating link speed, duplex mode and link partner presence.
* **RCTL (``0x0100``)**: Receiver control register; configures broadcast enable, multicast filters and buffer sizing.
* **TCTL (``0x0400``)**: Transmit control register; enables packet transmission and collision handling.
* **ICR / IMS (``0x00C0`` / ``0x00D0``)**: Interrupt Cause Read and Interrupt Mask Set registers for hardware IRQ dispatch.

Descriptor Ring Architecture
----------------------------

The controller communicates with the kernel via circular DMA descriptor rings:

1. **Receive (RX) Ring**: An array of 16-byte receive descriptors (``E1000RxDesc``). Each descriptor points to a dedicated 2048-byte physical memory frame. When a frame arrives from the physical wire, the hardware DMA engine writes the payload and sets the Descriptor Done (``DD``) status bit.
2. **Transmit (TX) Ring**: An array of 16-byte transmit descriptors (``E1000TxDesc``). The driver prepares outbound frames, writes packet lengths and advances the Transmit Tail pointer (``TDT``). To avoid race conditions and ring buffer corruption, the driver verifies that preceding descriptors have the ``DD`` bit set before overwriting ring slots.
