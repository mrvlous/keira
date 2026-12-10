.. SPDX-License-Identifier: GPL-2.0-only

arp Freestanding Core Utility
=============================

The ``arp`` executable (``/bin/arp``) is a freestanding Ring 3 core network utility that queries and displays the kernel Address Resolution Protocol (ARP) neighbor cache.

1. Architectural Purpose
========================

ARP neighbor table inspection in Keira adheres to strict separation of concerns and standard virtual filesystem telemetry:

1. **ProcFS Telemetry Interface**: The utility accesses ``/proc/net/arp``, which reflects active hardware-to-network protocol address bindings.
2. **Tabular Formatting**: Displays IP addresses, hardware link layer types (``ether``), ARP cache flags, resolved MAC hardware addresses, netmasks and interface names.
3. **Neighbor Cache Telemetry**: Facilitates diagnosing Layer 2 link-layer resolution without kernel-debugging consoles or third-party userspace daemons.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 10 11 46

   * - Option
     - Long Option
     - Description
   * - ``-a``
     - ``--all``
     - Displays all neighbor cache entries (default)
   * - ``-n``
     - ``--numeric``
     - Displays numerical IP addresses (do not resolve hostnames)
   * - ``-h``
     - ``--help``
     - Displays usage summary and exits with status 0

3. Usage Examples
=================

.. code-block:: bash

   # Display ARP neighbor cache:
   keira:/# arp
   Address                  HWtype  HWaddress           Flags Mask            Iface
   10.0.2.2                 ether   52:54:00:12:34:56   C     *               eth0
   10.0.2.3                 ether   52:54:00:12:34:57   C     *               eth0

4. Technical Specifications
===========================

- **Source Path**: ``userland/netutils/arp.c``
- **Binary Location**: ``/bin/arp``
- **Telemetry Source**: ``/proc/net/arp`` virtual filesystem node
- **Privilege Level**: Ring 3 unprivileged
- **Dependencies**: Freestanding ``libc.a`` (``<stdio.h>``, ``<stdlib.h>``, ``<string.h>``, ``<unistd.h>``)
