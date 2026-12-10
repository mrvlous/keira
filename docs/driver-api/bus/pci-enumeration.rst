.. SPDX-License-Identifier: GPL-2.0-only

PCI Bus Scanning & Resource Allocation
======================================

Configuration Mechanism & Addressing
------------------------------------

The Peripheral Component Interconnect (PCI) driver in ``crates/io/src/bus/pci.rs`` enumerates and configures hardware devices attached to PCI and PCI Express buses using PCI Configuration Mechanism 1 via ``pci_read_config_u32`` and ``pci_write_config_u32``:

* **PCI_CONFIG_ADDR (Port ``0xCF8``)**: 32-bit register specifying Bus (0-255), Slot (0-31), Function (0-7) and Register Offset.
* **PCI_CONFIG_DATA (Port ``0xCFC``)**: 32-bit data window for reading and writing configuration space dwords.

Device Discovery & BAR5 Recording
---------------------------------

During bus traversal, ``scanner::init()`` scans buses 0-7, slots 0-31 and functions 0-7 (for multi-function devices), populating up to 32 ``PciDevice`` entries in ``PCI_DEVICES`` (tracked by ``PCI_DEVICE_COUNT``):

1. **Device Identification**: Extracts ``vendor_id``, ``device_id``, ``class_code``, ``subclass`` and ``prog_if`` from configuration space.
2. **BAR5 Capture**: Reads Base Address Register 5 (offset ``0x24``) into ``PciDevice::bar5`` for AHCI and memory-mapped I/O controllers.
3. **Class Decoding**: Maps class and subclass codes to human-readable descriptions via ``pci_class_to_str``.
