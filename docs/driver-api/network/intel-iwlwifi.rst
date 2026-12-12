.. SPDX-License-Identifier: GPL-2.0-only

Intel Wireless 7260 (iwlwifi)
=============================

``crates/net/src/driver/iwlwifi.rs`` implements an experimental bare-metal PCIe
driver for Intel 7000/8000-series IEEE 802.11ac/n wireless network controllers
(CSR MMIO bringup, TLV firmware parsing and 802.11 encapsulation; full hardware
TX/RX DMA rings in progress).

Hardware Identification
-----------------------

The driver probes PCI Vendor ID ``0x8086`` (Intel Corporation) against
``IWLWIFI_DEVICE_IDS``:

- ``0x08B1`` / ``0x08B2`` (Intel Dual Band Wireless-AC 7260)
- ``0x08B3`` / ``0x08B4`` (Intel Dual Band Wireless-AC 3160)
- ``0x095A`` (Intel Dual Band Wireless-AC 7265)
- ``0x24F3`` (Intel Dual Band Wireless-AC 8260)

Driver Architecture
-------------------

- **CSR MMIO Initialization**: ``iwlwifi::init()`` enables PCI Bus Master and
  Memory Space access on BAR0, identity-maps the 128 KiB MMIO window via VMM
  ``PAGE_WRITABLE | PAGE_NO_CACHE`` when located above 1 GiB, wakes the MAC via
  ``CSR_GP_CNTRL`` (``MAC_ACCESS_REQ`` / ``MAC_CLOCK_READY``) and reads
  ``CSR_HW_REV``.
- **TLV Firmware Parser**: ``parse_iwl_ucode_tlv()`` validates ``IWL\n`` TLV
  ``.ucode`` headers (``iwlwifi-7260-17.ucode``) loaded via
  ``request_firmware()``.
- **NetDevice Trait**: ``IwlDevice`` implements ``NetDevice`` and exposes
  ``wlan0`` telemetry through ``/proc/net/wireless``.
