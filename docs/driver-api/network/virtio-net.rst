.. SPDX-License-Identifier: GPL-2.0-only

VirtIO Paravirtualized Network Driver (virtio-net)
==================================================

Subsystem Overview
------------------

The paravirtualized network driver in ``crates/net/src/driver/virtio.rs`` targets the OASIS VirtIO-Net PCI device (``VIRTIO_NET_VENDOR_ID = 0x1AF4``, ``VIRTIO_NET_DEVICE_ID = 0x1000``) via ``VirtioNetDevice`` (``io_base``, ``mac`` and ``active``), supporting optimized network throughput inside hypervisors (QEMU, KVM, Cloud-Hypervisor).

Split Virtqueue Architecture (Reference)
----------------------------------------

``crates/net/src/driver/virtio.rs`` currently implements VirtIO-Net PCI identification and device state tracking (``VirtioNetDevice``) while active hypervisor packet transport uses Intel e1000. Standard VirtIO-Net datapaths utilize split virtual queues:

* **Descriptor Table**: Array of 16-byte descriptors containing guest physical buffer addresses, lengths and chain flags (``VRING_DESC_F_NEXT``, ``VRING_DESC_F_WRITE``).
* **Available Ring**: Managed by the driver to pass descriptor chains to the hypervisor for processing.
* **Used Ring**: Managed by the hypervisor to return completed packet chains to the driver.

Hardware Capabilities & Negotiation
-----------------------------------

During initial device probing, the driver negotiates VirtIO feature flags:

* ``VIRTIO_NET_F_MAC``: Hardware MAC address provisioned by the hypervisor.
* ``VIRTIO_NET_F_STATUS``: Link status notifications indicating physical connection state.
* ``VIRTIO_NET_F_CSUM``: Hardware TCP/UDP checksum offloading for outbound packets.
