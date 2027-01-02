.. SPDX-License-Identifier: GPL-2.0-only

tail Freestanding Core Utility
==============================

The ``tail`` executable (``/bin/tail``) is a freestanding Ring 3 core utility that outputs the last part (default 10 lines or a specified number of lines) of files or standard input streams.

1. Architectural Purpose
========================

As part of Keira Milestone 37 (Text Processing Pipeline Suite), ``tail`` provides suffix extraction and log inspection capabilities:

1. **Ring 3 Privilege Isolation**: Executes entirely in unprivileged userspace, reading input via ``sys_read`` and emitting stream data to stdout.
2. **Circular Buffer Architecture**: Utilizes an in-memory circular line pointer ring buffer to capture the terminal lines of streaming pipelines without requiring unbounded heap allocation.
3. **Log & Stream Diagnostics**: Ideal for monitoring the most recent events in kernel system logs (for example ``dmesg | tail -n 5``), optional legacy ``/var/log`` files or truncating pipeline tails.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 10 13 44

   * - Option
     - Long Option
     - Description
   * - ``-n <N>``
     - *N/A*
     - Print the last N lines (default: 10; also accepts ``-<N>``)
   * - ``-h``
     - ``--help``
     - Display usage summary and exit with status 0

3. Usage Examples
=================

Slicing File Suffixes
---------------------

.. code-block:: bash

   # Outputting the last 2 lines of a file:
   keira:/# tail -n 2 /etc/hosts
   ::1		localhost
   10.0.2.15	keira

Log Inspection
--------------

.. code-block:: bash

   # Viewing the most recent kernel ring buffer entry:
   keira:/# dmesg | tail -n 1
   [     0.158230 ] ext4: mounted secondary EXT4 read-write volume on /mnt/ext4 (/dev/sdb)

4. Technical Specifications
===========================

- **Source Path**: ``userland/coreutils/tail.c``
- **Binary Location**: ``/bin/tail``
- **Privilege Level**: Ring 3 unprivileged
- **Supported Architectures**: ``x86_64`` (64-bit Long Mode), ``i686`` (32-bit Protected Mode)
- **Standard Library Dependency**: ``libc.a`` (freestanding minimal C runtime)
