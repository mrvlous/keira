.. SPDX-License-Identifier: GPL-2.0-only

Physical Memory Regions & Reservation Zones
===========================================

Boot-Time Memory Map Discovery
------------------------------

During early kernel initialization (``crates/mem/src/pmm/``), the Physical Memory Manager (PMM) iterates through the memory map provided by the Multiboot2 bootloader tags. Memory spans are categorized into usable and reserved ranges:

Standard Physical Memory Regions
--------------------------------

1. **Low Real-Mode Memory (``0x00000000 .. 0x000FFFFF``)**: The first 1 MiB is reserved for BIOS data structures, Interrupt Vector Table (IVT), BIOS Data Area (BDA) and the 16-bit real-mode Application Processor (AP) SMP bootstrap trampoline code at ``0x00008000``.
2. **Kernel Binary Footprint**: The physical memory range spanning the loaded kernel binary (including ``.text``, ``.rodata``, ``.data`` and ``.bss``) is registered as reserved in the global allocation bitmap.
3. **Initrd RAM Disk Spans**: The physical memory region holding the initial USTAR RAM disk image is preserved until unmounting.
4. **Usable Physical Frames**: All remaining conventional RAM reported by BIOS/UEFI e820 tables is registered with the binary buddy allocator for dynamic page allocation.
