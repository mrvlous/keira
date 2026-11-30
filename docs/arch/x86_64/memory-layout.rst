.. SPDX-License-Identifier: GPL-2.0-only

x86_64 Long Mode Virtual Memory Layout
======================================

Canonical Address Space Partitioning
------------------------------------

On 64-bit x86_64 Long Mode architectures, virtual memory addresses span 48 bits (4-level paging with 9 bits per level and 12-bit page offset). Keira enforces strict separation between userland and supervisor address spaces:

.. list-table::
   :header-rows: 1
   :widths: 30 25 45

   * - Virtual Address Range
     - Designation
     - Usage & Access Permissions
   * - ``0x0000_0000_0000_0000 .. 0x0000_0000_0000_FFFF``
     - Zero-Page Guard
     - Unmapped 64 KiB boundary trapping null dereferences.
   * - ``0x0000_0000_0001_0000 .. 0x0000_7FFF_FFFF_FFFF``
     - User Space (Ring 3)
     - Canonical lower-half user programs, heap, stack and libraries.
   * - ``0x0000_8000_0000_0000 .. 0xFFFF_7FFF_FFFF_FFFF``
     - Non-Canonical Hole
     - Hardware-faulting unaddressable region (traps to ``#GP``).
   * - ``0xFFFF_8000_0000_0000 .. 0xFFFF_87FF_FFFF_FFFF``
     - Physical Direct Map
     - Direct linear mapping of physical RAM for supervisor access.
   * - ``0xFFFF_FFFF_8000_0000 .. 0xFFFF_FFFF_FFFF_FFFF``
     - Kernel High Text & Data
     - Kernel binary segments (``.text``, ``.rodata``, ``.data``, ``.bss``).

Page Table Hierarchy
--------------------

Virtual address translation proceeds through four hierarchical page table levels anchored by the physical address in the ``CR3`` register:

1. **Page Map Level 4 (PML4)**: 512 entries of 8 bytes each, indexing bits 47:39.
2. **Page Directory Pointer Table (PDPT)**: Indexes bits 38:30 (1 GiB per entry).
3. **Page Directory (PD)**: Indexes bits 29:21 (2 MiB per entry).
4. **Page Table (PT)**: Indexes bits 20:12 (4 KiB physical base page per entry).
