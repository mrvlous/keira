.. SPDX-License-Identifier: GPL-2.0-only

Process Information Pseudo-Filesystem (ProcFS)
==============================================

Architecture & Dynamic Generation
---------------------------------

ProcFS (mounted at ``/proc``) is a virtual, in-memory pseudo-filesystem implemented in ``crates/fs/src/proc``. Rather than reading data from persistent storage, ProcFS dynamically serializes kernel telemetry, task control metrics and scheduler counters into text streams when read operations occur.

System-Wide Telemetry Nodes
---------------------------

.. list-table::
   :header-rows: 1
   :widths: 25 75

   * - Path
     - Content & Monitored Subsystems
   * - ``/proc/cpuinfo``
     - Processor model, family, stepping, core topology and active CPUID security features (SMEP, SMAP, UMIP, NX).
   * - ``/proc/meminfo``
     - Total physical RAM, available buddy allocator pages, active page cache memory and slab magazine consumption.
   * - ``/proc/mounts``
     - Table of active VFS mount points, filesystem types (FAT, EXT4, TmpFS, ProcFS, DevFS) and mount flags.
   * - ``/proc/version``
     - Monolithic kernel banner string, architecture, GCC/Rust toolchain version and compilation timestamp.
   * - ``/proc/uptime``
     - System uptime in seconds and idle time harvested from the High-Precision Event Timer (HPET) monotonic clock.
   * - ``/proc/daemons``
     - Status, PID, pass counters and dirty page metrics for active Ring 0 kernel daemons (``kthreadd``, ``kswapd0``, ``kflushd``).
   * - ``/proc/net/dev``
     - Per-interface network packet statistics (RX/TX bytes, packets, drops and errors) for ``lo`` and ``eth0``.

Per-Process Telemetry Nodes (``/proc/[pid]/``)
----------------------------------------------

For every active task, ProcFS exposes dedicated diagnostic nodes:

* ``/proc/[pid]/status``: Task name, execution state, PID, PPID, UID, EUID, GID and EGID.
* ``/proc/[pid]/cmdline``: Null-delimited command-line argument string passed during execution.
* ``/proc/[pid]/maps``: Virtual Memory Area (VMA) layout displaying mapped address ranges, permissions (``rwxp``) and backing files.
