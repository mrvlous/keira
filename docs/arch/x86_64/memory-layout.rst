.. SPDX-License-Identifier: GPL-2.0-only

x86_64 Long Mode Virtual Memory Layout
======================================

Canonical Address Space Partitioning
------------------------------------

On 64-bit x86_64 Long Mode architectures, virtual memory addresses span 48 bits (4-level paging with 9 bits per level and 12-bit page offset). Keira identity-maps the lower 1 GiB physical region for the freestanding kernel binary (linked at ``1 MiB`` in ``arch/x86/x86_64/linker.ld``) and isolates per-process Ring 3 userland mappings above the 1 GiB boundary with supervisor-only (`U/S = 0`) kernel pages:

.. list-table::
   :header-rows: 1
   :widths: 34 26 40

   * - Virtual Address Range
     - Designation
     - Usage & Access Permissions
   * - ``0x0000_0000_0000_0000 .. 0x0000_0000_0000_FFFF``
     - Low Real-Mode / Guard Region
     - Reserved IVT, BDA and unmapped null guard (``USER_MIN_ADDR = 0x10000``).
   * - ``0x0000_0000_0010_0000 .. 0x0000_0000_3FFF_FFFF``
     - Kernel Identity Region (1 GiB)
     - Kernel binary segments (``.text``, ``.rodata``, ``.data``, ``.bss``, ``.page_tables``), 1 MiB early heap and low physical direct map.
   * - ``0x0000_0000_4000_0000 .. 0x0000_4FFF_FFFF_FFFF``
     - User ELF & Heap (Ring 3)
     - Ring 3 userland executables (linked at ``0x4000_0000``) and ``brk`` heap.
   * - ``0x0000_5000_0000_0000 .. 0x0000_6FFF_FFFF_FFFF``
     - VMA ``mmap`` Arena
     - Anonymous and shared ``mmap`` allocations (``MMAP_START .. MMAP_END``).
   * - ``0x0000_7FFF_FFD8_0000 .. 0x0000_7FFF_FFE0_0000``
     - User Stack Window
     - Guarded Ring 3 stack region (``USER_STACK_BOTTOM .. USER_STACK_TOP``).
   * - ``0x0000_8000_0000_0000 .. 0xFFFF_7FFF_FFFF_FFFF``
     - Non-Canonical Hole
     - Hardware-faulting unaddressable gap (traps to ``#GP``).

Page Table Hierarchy
--------------------

Virtual address translation proceeds through four hierarchical page table levels anchored by the physical address in the ``CR3`` register:

1. **Page Map Level 4 (PML4)**: 512 entries of 8 bytes each, indexing bits 47:39.
2. **Page Directory Pointer Table (PDPT)**: Indexes bits 38:30 (1 GiB per entry).
3. **Page Directory (PD)**: Indexes bits 29:21 (2 MiB per entry).
4. **Page Table (PT)**: Indexes bits 20:12 (4 KiB physical base page per entry).
