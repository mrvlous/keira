.. SPDX-License-Identifier: GPL-2.0-only

PCI Bus Scanning & Resource Allocation
======================================

Configuration Mechanism & Addressing
------------------------------------

The Peripheral Component Interconnect (PCI) driver in ``crates/io/src/pci/`` enumerates and configures hardware devices attached to PCI and PCI Express buses using PCI Configuration Mechanism 1:

* **CONFIG_ADDRESS (Port ``0xCF8``)**: 32-bit register specifying Bus (0-255), Device (0-31), Function (0-7) and Register Offset.
* **CONFIG_DATA (Port ``0xCFC``)**: 32-bit data window for reading and writing configuration space words.

Base Address Register (BAR) Decoding
------------------------------------

During bus traversal, the driver reads the 6 standard Base Address Registers for each discovered device:

1. **Memory-Mapped I/O (MMIO)**: BARs with bit 0 cleared indicate physical memory addresses. The driver queries the required size by writing ``0xFFFFFFFF`` and reading back the mask.
2. **Port I/O**: BARs with bit 0 set specify legacy x86 I/O port ranges.
3. **Bus Mastering & Command Configuration**: The driver enables Bus Mastering (Command bit 2), Memory Space (Command bit 1) and I/O Space (Command bit 0) to allow DMA engine operations.
