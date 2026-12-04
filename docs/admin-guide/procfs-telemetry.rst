.. SPDX-License-Identifier: GPL-2.0-only

ProcFS Telemetry & Operational Inspection
=========================================

System Monitoring via Standard Utilities
----------------------------------------

System administrators inspect kernel runtime telemetry directly through standard command-line utilities (such as ``cat``, ``ps``, ``sysinfo`` and ``df``) targeting the pseudo-filesystem mounted at ``/proc``:

Operational Inspection Commands
-------------------------------

.. code-block:: bash

   # Display processor architecture and CPUID security mitigation flags
   cat /proc/cpuinfo

   # Monitor physical RAM allocation, buddy pages and active page cache
   cat /proc/meminfo

   # Verify active virtual filesystem mount points and block devices
   cat /proc/mounts

   # Inspect active background Ring 0 daemons and writeback passes
   cat /proc/daemons

   # Monitor network packet throughput, drop counters and interface status
   cat /proc/net/dev

   # Inspect IEEE 802.11 wireless LAN telemetry and link quality
   cat /proc/net/wireless

Process-Specific Diagnostics
----------------------------

Process internals are inspected by traversing numeric process directory trees (``/proc/[pid]/``), examining memory mappings (``maps``), command line invocation parameters (``cmdline``) and execution credentials (``status``).
