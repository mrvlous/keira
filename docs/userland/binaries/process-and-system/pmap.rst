.. SPDX-License-Identifier: GPL-2.0-only

pmap Freestanding Core Utility
==============================

The ``pmap`` executable (``/bin/pmap``) is a freestanding Ring 3 core utility that reports the virtual memory map and address space layout of a process.

1. Architectural Purpose
========================

In accordance with UNIX purity in Keira ``v0.11.0`` (introduced in ``v0.8.0``), address space inspection is decoupled from the Ring 0 supervisor console and implemented as a freestanding unprivileged Ring 3 binary:

1. **Ring 3 Privilege Isolation**: Executes entirely in unprivileged Ring 3, inspecting process address space mappings via ``/proc/[pid]/maps``.
2. **Canonical Output Formatting**: Parses ``/proc/[pid]/maps`` records and emits standard columns for virtual address range, size in KiB, permission bits, backing offset and mapping description.
3. **Multi-Target Inspection**: Accepts one or more target process IDs on the command line or defaults to inspecting the current ``pmap`` process (via ``getpid()``) when no arguments are provided.
4. **Summary Memory Accounting**: Tallies total virtual address space size and summarizes total mapped kilobytes.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 10 11 55

   * - Option
     - Long Option
     - Description
   * - ``-x``
     - ``--extended``
     - Displays extended address mappings
   * - ``-d``
     - ``--device``
     - Shows device and inode mapping columns
   * - ``-h``
     - ``--help``
     - Displays usage summary and exits with status 0

3. Usage Examples
=================

Inspecting Current Process
--------------------------

.. code-block:: bash

   keira:/# pmap 1
   1: /bin/init
   Address           Kbytes Mode  Offset           Mapping
   0000000000400000      16 r-xp  0000000000000000 /bin/init
   0000000000404000       4 r--p  0000000000004000 /bin/init
   0000000000405000       4 rw-p  0000000000005000 /bin/init
   0000000000406000      64 rw-p  0000000000000000 [heap]
   00007fffffdde000     128 rw-p  0000000000000000 [stack]
   ---------------- -------
   total kB             216

Inspecting Via Canonical Symlink
--------------------------------

.. code-block:: bash

   keira:/# pmap 1
