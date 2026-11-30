.. SPDX-License-Identifier: GPL-2.0-only

User Datagram Protocol (UDP)
============================

Transport Architecture
----------------------

The UDP implementation in ``crates/net/src/udp/`` provides lightweight, connectionless datagram transport on top of IPv4 (IP Protocol 17). It serves as the foundation for DNS queries and DHCP autoconfiguration.

Datagram Header Layout
----------------------

The UDP header occupies 8 contiguous bytes:

* **Source Port (16 bits)**: Transmitting application port or kernel-assigned ephemeral port (range 49152 to 65535).
* **Destination Port (16 bits)**: Target service port on the destination host.
* **Length (16 bits)**: Total datagram length in bytes (8-byte header plus data payload).
* **Checksum (16 bits)**: One's complement checksum computed over an IPv4 pseudo-header and the UDP datagram.

Ephemeral Port Allocation
-------------------------

When an application binds or transmits datagrams without specifying an explicit source port, the kernel generates an ephemeral port using an atomic Compare-And-Swap (CAS) counter with cycle wrap-around, ensuring non-overlapping port assignment across concurrent threads.
