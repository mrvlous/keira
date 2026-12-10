.. SPDX-License-Identifier: GPL-2.0-only

head Freestanding Core Utility
==============================

The ``head`` executable (``/bin/head``) is a freestanding Ring 3 core utility that outputs the first part (default 10 lines or a specified number of lines) of files or standard input streams.

1. Architectural Purpose
========================

As part of Keira Milestone 37 (Text Processing Pipeline Suite), ``head`` enables prefix stream slicing:

1. **Ring 3 Privilege Isolation**: Executes entirely in unprivileged userspace, reading input via ``sys_read`` and emitting stream data to stdout.
2. **Flexible Line Truncation**: Supports line-based prefix extraction via ``-n <lines>`` or numeric shorthand ``-<lines>``.
3. **Multi-File Headers**: When operating on multiple file arguments, prints ``==> <file> <==`` header separators before each file.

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
     - Print the first N lines (default: 10; also accepts ``-<N>``)
   * - ``-h``
     - ``--help``
     - Display usage summary and exit with status 0

3. Usage Examples
=================

Slicing File Prefixes
---------------------

.. code-block:: bash

   # Outputting the first 2 lines of a file:
   keira:/# head -n 2 /etc/hosts
   127.0.0.1	localhost
   ::1		localhost

   # Using numeric shorthand for the first 5 lines:
   keira:/# head -5 /tmp/main.c

Pipeline Truncation
-------------------

.. code-block:: bash

   # Restricting process table output to top 3 lines:
   keira:/# ps | head -n 3
     PID  PPID USER     STAT   COMMAND
       0     0 root     R      kernel_shell
       1     0 root     S      /bin/sh

4. Technical Specifications
===========================

- **Source Path**: ``userland/coreutils/head.c``
- **Binary Location**: ``/bin/head``
- **Privilege Level**: Ring 3 unprivileged
- **Supported Architectures**: ``x86_64`` (64-bit Long Mode), ``i686`` (32-bit Protected Mode)
- **Standard Library Dependency**: ``libc.a`` (freestanding minimal C runtime)
