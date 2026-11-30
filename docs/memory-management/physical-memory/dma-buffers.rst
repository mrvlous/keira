.. SPDX-License-Identifier: GPL-2.0-only

Direct Memory Access (DMA) Buffers & Bounce Pages
=================================================

Subsystem Overview
------------------

Hardware device drivers in Keira (including AHCI SATA, IDE and Intel e1000 Ethernet) require physically contiguous memory buffers that can be addressed directly by hardware DMA controllers without CPU intervention.

Physical Memory Zone Allocation
-------------------------------

1. **ZONE_DMA Allocation**: Peripheral controllers restricted to 24-bit physical address space (such as legacy ISA devices) request buffers from ``ZONE_DMA`` (physical addresses below 16 MiB).
2. **ZONE_NORMAL Allocation**: Modern 32-bit and 64-bit PCI bus-mastering controllers allocate DMA descriptor rings and packet staging buffers from ``ZONE_NORMAL``.
3. **Cache Line Flushing**: Before hardware doorbells or transmit triggers are asserted, drivers execute cache flushes (or write-combining buffer flushes) to guarantee that hardware controllers observe consistent memory states.
