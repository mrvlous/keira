.. SPDX-License-Identifier: GPL-2.0-only

Parallel ATA & IDE Storage Controller Driver
============================================

Overview & Channel Architecture
-------------------------------

The IDE/ATA driver in ``crates/io/src/storage/ide.rs`` interfaces with legacy Parallel ATA storage controllers and ATAPI optical drives via standard legacy I/O port ranges:

* **Primary Channel**: I/O ports ``0x1F0 - 0x1F7`` with control/status at ``0x3F6``.
* **Secondary Channel**: I/O ports ``0x170 - 0x177`` with control/status at ``0x376``.

Status Register Polling & Invariants
------------------------------------

Safe communication with IDE hardware requires strict verification of controller state before reading or writing data:

1. **Busy Bit Polling**: The driver repeatedly checks that ``STATUS_BSY`` (bit 7) is cleared before inspecting status flags. Attempting to evaluate error or data request bits while ``STATUS_BSY`` is set yields undefined behavior on legacy controllers.
2. **Error & Data Request Verification**: Once ``STATUS_BSY`` clears, the driver verifies that ``STATUS_ERR`` (bit 0) is 0 and ``STATUS_DRQ`` (bit 3) is asserted before transferring sector bytes.
3. **Sector I/O Operations**: Data transfers occur via 16-bit word operations on data port ``0x1F0``, reading 256 words (512 bytes) per sector under spinlock protection.
