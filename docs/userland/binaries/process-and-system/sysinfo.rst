.. SPDX-License-Identifier: GPL-2.0-only

sysinfo System Telemetry Utility
================================

Utility Overview
----------------

The ``sysinfo`` utility (``/bin/sysinfo``, ``userland/sysutils/sysinfo/``) displays hardware, kernel, memory and runtime telemetry retrieved via system calls (such as ``sys_getpid`` and ``sys_uptime``) and configuration files such as ``/etc/hostname``:

Telemetry Information Categories
--------------------------------

* **Kernel Release & Identity**: Kernel release name, semantic version, target architecture (``i686`` or ``x86_64``) and build timestamp.
* **CPU Topology & Capabilities**: Detected processor model, CPU core count, clock frequency and instruction set extensions (e.g. SSE, AVX, TSC).
* **Physical & Virtual Memory**: Total installed physical RAM, free memory, kernel heap allocation and slab cache pages.
* **Storage & Filesystem Volumes**: Detected storage controllers (IDE, AHCI SATA, NVMe), active partition mount points and filesystem free space.
* **System Uptime & Scheduler Metrics**: Monotonic uptime retrieved from HPET timer ticks, context switch counters and active task counts.

Command-Line Options
--------------------

* ``-h, --help``: Display usage summary and exit cleanly with status 0.
