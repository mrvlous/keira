.. SPDX-License-Identifier: GPL-2.0-only

sysinfo.elf System Telemetry Utility
====================================

Utility Overview
----------------

The ``sysinfo.elf`` utility displays comprehensive hardware, kernel, memory and runtime telemetry retrieved directly via system calls (such as ``sysinfo``) and the ``/proc`` pseudo-filesystem:

Telemetry Information Categories
--------------------------------

* **Kernel Release & Identity**: Kernel release name, semantic version, target architecture (``i686`` or ``x86_64``) and build timestamp.
* **CPU Topology & Capabilities**: Detected processor model, CPU core count, clock frequency and instruction set extensions (e.g. SSE, AVX, TSC).
* **Physical & Virtual Memory**: Total installed physical RAM, free memory, kernel heap allocation, slab cache pages and swap usage.
* **Storage & Filesystem Volumes**: Detected storage controllers (IDE, AHCI SATA, NVMe), active partition mount points and filesystem free space.
* **System Uptime & Scheduler Metrics**: Monotonic uptime retrieved from HPET timer ticks, context switch counters and active task counts.
