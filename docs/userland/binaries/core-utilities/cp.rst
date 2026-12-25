.. SPDX-License-Identifier: GPL-2.0-only

cp Freestanding Core Utility
============================

The ``cp`` executable (``/bin/cp``) is a freestanding Ring 3 core utility that copies files and directory trees inside the virtual filesystem.

1. Architectural Purpose
========================

File copying is implemented entirely in userspace using standard POSIX file descriptor and directory system calls:

1. **Streaming File Copy**: Reads source files in bounded 1 KiB chunks and writes identical data to the destination without kernel buffering dependencies.
2. **Recursive Directory Copy**: Uses ``opendir``/``readdir``, ``mkdir`` and ``stat`` to reproduce nested directory hierarchies and preserve symbolic links when encountered during traversal.
3. **Destination Safety**: Supports multiple sources into an existing directory, self-copy detection, force overwrite, no-clobber and mode preservation flags.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 10 14 60

   * - Option
     - Long Option
     - Description
   * - ``-r``, ``-R``
     - ``--recursive``
     - Copy directories recursively
   * - ``-f``
     - ``--force``
     - Remove existing destination files before copying
   * - ``-n``
     - ``--no-clobber``
     - Do not overwrite an existing file
   * - ``-p``
     - ``--preserve``
     - Preserve mode bits on copied files and directories
   * - ``-v``
     - ``--verbose``
     - Print each source and destination pair copied
   * - ``-h``
     - ``--help``
     - Display usage summary and exit with status 0

3. Usage Examples
=================

.. code-block:: bash

   # Copy a single file:
   keira:/# echo hello > /tmp/source.txt
   keira:/# cp /tmp/source.txt /tmp/copy.txt

   # Copy a directory tree recursively:
   keira:/# cp -r /tmp/build /tmp/build_backup

   # Copy multiple files into an existing directory:
   keira:/# cp /tmp/source.txt /tmp/copy.txt /tmp/archive/

   # Preserve permissions with verbose output:
   keira:/# cp -pv /tmp/source.txt /tmp/source_keep.txt

4. Technical Specifications
===========================

- **Source Path**: ``userland/coreutils/cp.c``
- **Binary Location**: ``/bin/cp``
- **System Calls**: ``SYS_OPEN``, ``SYS_READ``, ``SYS_WRITE``, ``SYS_CLOSE``, ``SYS_STAT``, ``SYS_MKDIR``, ``SYS_GETDENTS``, ``SYS_SYMLINK``, ``SYS_READLINK``, ``SYS_CHMOD`` and ``SYS_UNLINK``
- **Privilege Level**: Ring 3 unprivileged
