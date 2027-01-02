.. SPDX-License-Identifier: GPL-2.0-only

Journey Milestone 16: Canonical UNIX FHS & Root Control Plane
=============================================================

Milestone 16 establishes the architectural foundation for Keira's FHS Virtual Filesystem (VFS) layout, updated through the current ``v0.12.0`` release. It standardizes the runtime VFS hierarchy and configures userspace execution to start in the root directory (``/``) with the Ring 3 prompt ``keira:/#`` (and the Ring 0 supervisor prompt ``ring0@keira:/#``).

1. Architectural Motivation
===========================

Early versions of Keira utilized ad-hoc filesystem mount prefixes inherited from early prototyping. While sufficient for isolated testing, this legacy design diverged from POSIX and Linux architectural conventions:

- Binaries, device nodes and pseudo-filesystems resided under fragmented namespaces.
- The interactive shell booted into ``/bin`` instead of root (``/``), diverging from standard UNIX early rescue and minimal kernel behaviors.
- Core dump diagnostics, temporary files and configuration endpoints lacked uniform directory boundaries.

Milestone 16 refactors the entire VFS router, pseudo-filesystems (ProcFS and DevFS), storage block drivers (FAT16 and EXT4), system calls and userland binaries to enforce 100% compliance with standard UNIX FHS.

.. code-block:: text

   graph TD
       Root["Root Directory (/)"] --> Bin["/bin<br/><i>Userland & Diagnostic Binaries</i>"]
       Root --> Dev["/dev<br/><i>Device Nodes (tty, null, zero, urandom)</i>"]
       Root --> Proc["/proc<br/><i>Kernel & Task Telemetry (cpuinfo, meminfo)</i>"]
       Root --> Sys["/sys<br/><i>Hardware & Subsystem Attributes</i>"]
       Root --> Etc["/etc<br/><i>Host Configuration (hostname, hosts)</i>"]
       Root --> Include["/include<br/><i>Freestanding C Standard Headers</i>"]
       Root --> Lib["/lib<br/><i>Static Libraries (libc.a)</i>"]
       Root --> Tmp["/tmp<br/><i>Volatile Scratch Files (main.c)</i>"]
       Root --> Var["/var/log<br/><i>System Diagnostics & Core Dumps</i>"]

2. Canonical Directory Hierarchy Specifications
===============================================

.. list-table::
   :header-rows: 1
   :widths: 10 15 88

   * - VFS Path
     - Backend Driver
     - Purpose and Permitted Contents
   * - ``/``
     - VFS Root Router
     - Primary namespace root; initial shell landing path (``keira:/#``)
   * - ``/bin``
     - FAT16 / Ext4
     - Executable binaries (``test_threads``, ``sysinfo``, ``kcc``, ``app``)
   * - ``/dev``
     - DevFS
     - Character and pseudo-device nodes (``/dev/tty``, ``/dev/null``, ``/dev/zero``, ``/dev/urandom``)
   * - ``/proc``
     - ProcFS
     - Read-only kernel runtime telemetry (``/proc/version``, ``/proc/meminfo``, ``/proc/cpuinfo``)
   * - ``/sys``
     - SysFS
     - Hardware topology and kernel subsystem state nodes
   * - ``/etc``
     - FAT16 / Ext4
     - Optional host configuration and bootstrap files (``/etc/hostname``, ``/etc/hosts`` and ``/etc/init.sh``)
   * - ``/include``
     - FAT16 / Ext4
     - Freestanding C standard library headers (``stdio.h``, ``stdlib.h``, ``string.h``)
   * - ``/lib``
     - FAT16 / Ext4
     - Static compiler runtime archives (``libc.a``, ``crt0.o``)
   * - ``/tmp``
     - FAT16 / Ext4
     - Ephemeral compilation scratch space (``/tmp/main.c``)
   * - ``/var/log``
     - FAT16 / Ext4
     - Persistent crash dumps and panic diagnostics (``/var/log/core_*.dmp``)

3. Real-Time Telemetry & Shell Verification
===========================================

.. code-block:: text

   Keira Kernel 0.12.0 (x86_64)

   ring0@keira:/# system
   Keira Monolithic Kernel v0.12.0
   Target Architecture : x86_64-unknown-none (64-Bit Long Mode)
   SMP Cores Active    : 2 Cores Online (APIC Preemption @ 1000 Hz)
   Memory Total / Free : 256 MiB / 238 MiB
   Active VFS Mounts   : Standard UNIX FHS (/bin, /dev, /proc, /sys, /etc, /include, /lib, /tmp, /var/log)
   System Status       : UP & RUNNING [OK]

   ring0@keira:/# disk
   Active Drive (ahci0) Size: 32 MB (65536 sectors)
   Filesystem:    FAT16
   Cluster Size:  2048 bytes (4 sectors)

   ring0@keira:/# run /bin/ls /etc
   hostname  hosts

   ring0@keira:/# run /bin/cat /etc/hostname
   keira

   ring0@keira:/# run /bin/sysinfo
   Keira Kernel Version : 0.12.0 (x86_64)
   Online Processors    : 2 Cores Active
   Program exited normally.

4. Cross-Architecture Verification
==================================

Milestone 16 is verified across both supported bare-metal targets:

1. **x86_64 Long Mode**: Boots directly into ``keira:/#`` , executes 64-bit Ring 3 ELFs, handles multi-core APIC interrupts and passes 100% of syscall ABI stress vectors.
2. **i686 Protected Mode**: Boots into the Ring 0 supervisor console (``ring0@keira:/#``), maintains full VFS FHS path parity, executes 32-bit Ring 3 ELFs on demand via ``run`` and validates fault containment without kernel panic.
