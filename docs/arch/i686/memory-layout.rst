.. SPDX-License-Identifier: GPL-2.0-only

i686 Protected Mode Memory Layout & 3G/1G Split
===============================================

Address Space Organization
--------------------------

On 32-bit i686 systems, the 4 GiB virtual address space is partitioned according to the standard 3G/1G UNIX split:

.. list-table::
   :header-rows: 1
   :widths: 25 25 50

   * - Virtual Address Range
     - Designation
     - Usage & Access Permissions
   * - ``0x00000000 .. 0x0000FFFF``
     - Zero-Page Guard
     - Unmapped 64 KiB boundary trapping null pointer dereferences.
   * - ``0x00010000 .. 0xBFFFFFFF``
     - User Space (Ring 3)
     - 3 GiB userland region for execution binaries, heap and stack.
   * - ``0xC0000000 .. 0xF7FFFFFF``
     - Kernel Direct Mapping
     - 896 MiB physical direct mapping (LowMem) for kernel allocations.
   * - ``0xF8000000 .. 0xFFFFFFFF``
     - Kernel HighMem & MMIO
     - 128 MiB dynamic window for high physical frames and device I/O.

Two-Level Paging Architecture
-----------------------------

On i686 with standard 32-bit paging, address translation utilizes two table levels:

1. **Page Directory (PD)**: Root table anchored by the ``CR3`` register, containing 1024 entries of 4 bytes each (indexing bits 31:22).
2. **Page Table (PT)**: Second-level table containing 1024 entries of 4 bytes each (indexing bits 21:12), referencing 4 KiB physical page frames.
