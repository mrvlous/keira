.. SPDX-License-Identifier: GPL-2.0-only

Atheros ath9k Wireless Controller
=================================

``crates/net/src/driver/ath9k.rs`` implements an experimental bare-metal PCIe
driver for Atheros AR9xxx IEEE 802.11n wireless network controllers (PCIe/MMIO
bringup and 802.11 encapsulation; full hardware TX/RX DMA rings in progress).

Hardware Identification
-----------------------

The driver probes PCI Vendor ID ``0x168C`` (Qualcomm Atheros) against
``ATH9K_DEVICE_IDS``:

- ``0x002B`` (AR9285 PCIe)
- ``0x002E`` (AR9287 PCIe)
- ``0x0030`` (AR9380/AR9390 PCIe)
- ``0x0032`` (AR9485 PCIe)
- ``0x0034`` (AR9462 PCIe)
- ``0x0036`` (AR9565 PCIe)

Driver Architecture
-------------------

- **NetDevice Trait** (``crates/net/src/driver/mod.rs``): ``Ath9kDevice``
  implements the unified ``NetDevice`` abstraction (``name``, ``mac_addr``,
  ``is_link_up``, ``transmit``, ``poll_rx`` and ``stats``).
- **MMIO & DMA Setup**: ``ath9k::init()`` enables PCI Bus Master and Memory
  Space access on BAR0, identity-maps the 128 KiB MMIO window via VMM
  ``PAGE_WRITABLE | PAGE_NO_CACHE`` when located above 1 GiB, soft-resets the
  MAC via ``AR_RC`` (``0x4000``), clears ``AR_IMR``, reads the silicon revision
  from ``AR_SREV`` (``0x4020``), reads the station MAC address from
  ``AR_STA_ID0``/``AR_STA_ID1`` and sets ``WIFI_STATE.hw_present`` for ``wlan0``
  when hardware is present.
- **Kconfig Symbol**: Controlled by ``CONFIG_NET_WIFI`` in
  ``crates/net/Kconfig``.
