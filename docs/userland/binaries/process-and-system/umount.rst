.. SPDX-License-Identifier: GPL-2.0-only

umount Freestanding Core Utility
================================

The ``umount`` executable (``/bin/umount``) is a freestanding Ring 3 core utility that detaches mounted filesystems from the virtual directory hierarchy.

1. Architectural Purpose
========================

Filesystem detachment is performed from userspace via the kernel ``SYS_UMOUNT`` system call vector:

1. **VFS Detachment**: Unmounts the filesystem mounted at the specified target directory or device via ``umount2()`` (vector 95).
2. **Forced Unmount Support**: Passes a force flag when ``-f`` or ``--force`` is specified.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 12 16 56

   * - Option
     - Long Option
     - Description
   * - ``-f``
     - ``--force``
     - Forces unmount of the target filesystem
   * - ``-h``
     - ``--help``
     - Displays usage summary and exits with status 0

3. Usage Examples
=================

.. code-block:: bash

   # Unmount a filesystem by mount point:
   keira:/# umount /mnt
   umount: successfully unmounted /mnt

   # Force unmount a busy mount point:
   keira:/# umount -f /mnt
   umount: successfully unmounted /mnt

4. Technical Specifications
===========================

- **Source Path**: ``userland/sysutils/umount.c``
- **Binary Location**: ``/bin/umount``
- **Privilege Level**: Ring 3 (requires root privileges in Ring 0 for unmount)
- **System Call**: ``sys_umount2`` / ``SYS_UMOUNT`` (vector 95)
