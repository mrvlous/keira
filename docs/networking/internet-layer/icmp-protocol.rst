.. SPDX-License-Identifier: GPL-2.0-only

Internet Control Message Protocol (ICMP)
========================================

Overview & Protocol Role
------------------------

The ICMP subsystem in ``crates/net/src/icmp/`` handles network diagnostic queries, error reporting and routing telemetry directly on top of IPv4 (IP Protocol 1).

Supported Message Types
-----------------------

.. list-table::
   :header-rows: 1
   :widths: 15 15 70

   * - Type
     - Code
     - Description & Usage
   * - 0
     - 0
     - **Echo Reply**: Generated in response to an incoming Echo Request.
   * - 3
     - 0-3
     - **Destination Unreachable**: Network, host, protocol or port unreachable.
   * - 8
     - 0
     - **Echo Request**: Transmitted by the userspace ``ping`` utility.
   * - 11
     - 0
     - **Time Exceeded**: Time-to-Live (TTL) decremented to 0 during routing.

Checksum Calculation & Packet Reflection
----------------------------------------

ICMP messages incorporate a 16-bit one's complement Internet checksum covering the entire ICMP header and payload. When the kernel receives an incoming Echo Request (Type 8), it mirrors the sequence number, identifier and arbitrary data payload back to the sender as an Echo Reply (Type 0) with zero context switch overhead.
