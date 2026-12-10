.. SPDX-License-Identifier: GPL-2.0-only

Keira Layered Bare-Metal Network Stack
======================================

The ``net`` domain provides a self-contained bare-metal network stack spanning Layer 2 Ethernet through Layer 7 TLS 1.3 and firewall filtering.

Network Stack Architecture
--------------------------

.. code-block:: text

   Application / Sockets  (socket/)
     |-- TLS 1.3 Engine   (tls/)    --> TCP State Machine (tcp/)
     |-- DNS Client       (dns/)    --> UDP Datagrams     (udp/)
     '-- DHCP Client      (dhcp/)   --> UDP Datagrams     (udp/)
                                            |
                                            v
                              IPv4 Protocol & ICMP (ip/, icmp/)
                                            |
                                            v
                              Firewall & eBPF      (filter/)
                                            |
                                            v
                              Ethernet II & ARP    (ethernet/, arp/)
                                            |
                                            v
                              Network Drivers      (driver/: e1000, rtl8139, virtio, ath9k, iwlwifi, loopback)

Submodule Index
---------------

.. list-table::
   :header-rows: 1
   :widths: 35 17 71

   * - Submodule
     - Focus Area
     - Description
   * - ``ethernet/``, ``arp/``
     - Data Link Layer
     - Ethernet II framing and ARP cache resolution
   * - ``ip/``, ``icmp/``
     - Network Layer
     - IPv4 packet handling, routing and ICMP echo
   * - ``udp/``, ``tcp/``
     - Transport Layer
     - UDP datagrams and stateful TCP connection engine
   * - ``dhcp/``, ``dns/``, ``tls/``
     - Application Layer
     - DHCP network auto-config, DNS resolver and native TLS 1.3
   * - ``socket/``
     - Socket Layer
     - BSD socket descriptor table, handle abstraction and loopback reflection
   * - ``driver/``, ``wifi/``
     - Network Drivers
     - Intel e1000, Realtek RTL8139, VirtIO-Net, Atheros ath9k, Intel iwlwifi and Loopback (``lo``)
   * - ``filter/``
     - Packet Filtering
     - Stateful packet inspection firewall and in-kernel eBPF
