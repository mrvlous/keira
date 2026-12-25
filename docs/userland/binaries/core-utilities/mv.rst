.. SPDX-License-Identifier: GPL-2.0-only

mv Freestanding Core Utility
============================

The ``mv`` executable (``/bin/mv``) is a freestanding Ring 3 core utility that moves or renames files and directories inside the virtual filesystem.

1. Architectural Purpose
========================

Because Keira's VFS exposes unlink and create operations rather than a native rename system call, ``mv`` performs a userspace copy-then-remove sequence:

1. **File Rename and Move**: Copies source contents to the destination path, preserves mode bits and unlinks the original file after a successful copy.
2. **Directory Move**: Recursively copies directory trees, preserving symbolic links and permissions, then removes the original tree.
3. **Overwrite Control**: Supports forced replacement, no-clobber protection and verbose reporting while rejecting self-moves and moves into descendant directories.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 10 14 60

   * - Option
     - Long Option
     - Description
   * - ``-f``
     - ``--force``
     - Remove existing destination files before moving
   * - ``-n``
     - ``--no-clobber``
     - Do not overwrite an existing file
   * - ``-v``
     - ``--verbose``
     - Print each source and destination pair moved
   * - ``-h``
     - ``--help``
     - Display usage summary and exit with status 0

3. Usage Examples
=================

.. code-block:: bash

   # Rename a file in place:
   keira:/# echo data > /tmp/old.txt
   keira:/# mv /tmp/old.txt /tmp/new.txt

   # Move a file into a directory:
   keira:/# mv /tmp/new.txt /tmp/archive/

   # Move a directory tree:
   keira:/# mv /tmp/build /tmp/build_moved

   # Move with verbose output:
   keira:/# mv -v /tmp/archive/new.txt /tmp/new_final.txt

4. Technical Specifications
===========================

- **Source Path**: ``userland/coreutils/mv.c``
- **Binary Location**: ``/bin/mv``
- **System Calls**: ``SYS_OPEN``, ``SYS_READ``, ``SYS_WRITE``, ``SYS_CLOSE``, ``SYS_STAT``, ``SYS_MKDIR``, ``SYS_GETDENTS``, ``SYS_SYMLINK``, ``SYS_READLINK``, ``SYS_CHMOD`` and ``SYS_UNLINK``
- **Privilege Level**: Ring 3 unprivileged
