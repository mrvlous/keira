.. SPDX-License-Identifier: GPL-2.0-only

mount Freestanding Core Utility
===============================

The ``mount`` executable (``/bin/mount``) is a freestanding Ring 3 core utility that attaches filesystems to the virtual directory hierarchy or displays currently mounted filesystems.

1. Architectural Purpose
========================

Filesystem attachment and mount-table inspection are handled from userspace via the kernel ``SYS_MOUNT`` system call vector and ProcFS:

1. **Dynamic Filesystem Mounting**: Attaches block devices or virtual filesystems (``fat``, ``procfs``, ``devfs``, ``tmpfs``, ``ext4``) at a target directory via ``mount()`` (vector 94).
2. **Mount Flag Parsing**: Translates comma-separated mount options (``ro``, ``nosuid``, ``nodev``, ``noexec``, ``remount``) into kernel ``MS_*`` bitmask flags.
3. **Mount Table Inspection**: When invoked without operands, reads ``/proc/mounts`` and prints each active mount entry.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 16 18 56

   * - Option
     - Long Option
     - Description
   * - ``-t <FSTYPE>``
     - ``--type <FSTYPE>``
     - Specifies the filesystem type (defaults to ``fat``)
   * - ``-o <OPTS>``
     - ``--options <OPTS>``
     - Comma-separated mount options (``ro``, ``nosuid``, ``nodev``, ``noexec``, ``remount``)
   * - ``-h``
     - ``--help``
     - Displays usage summary and exits with status 0

3. Usage Examples
=================

.. code-block:: bash

   # Display currently mounted filesystems:
   keira:/# mount
   /dev/sda1 on / type fat (rw)
   procfs on /proc type procfs (rw)

   # Mount a tmpfs filesystem at /tmp:
   keira:/# mount -t tmpfs none /tmp
   mount: successfully mounted none on /tmp (type tmpfs)

   # Remount a filesystem read-only:
   keira:/# mount -o ro,remount /dev/sda1 /mnt
   mount: successfully mounted /dev/sda1 on /mnt (type fat)

4. Technical Specifications
===========================

- **Source Path**: ``userland/sysutils/mount.c``
- **Binary Location**: ``/bin/mount``
- **Privilege Level**: Ring 3 (requires root privileges in Ring 0 for mount mutation)
- **System Call**: ``sys_mount`` (vector 94)
