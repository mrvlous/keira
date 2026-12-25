.. SPDX-License-Identifier: GPL-2.0-only

ln Freestanding Core Utility
============================

The ``ln`` executable (``/bin/ln``) is a freestanding Ring 3 core utility that creates hard links on EXT4 and symbolic links to files and directories across Keira's monolithic Virtual File System (VFS).

1. Architectural Purpose
========================

In accordance with Keira's freestanding pure-kernel architecture:

1. **Kernel Link Engines**: Hard links use Vector 115 (``SYS_LINK``) to add a directory entry pointing at the existing EXT4 inode and increment its link count. Symbolic links use canonical ``symlink()`` (Vector 92 ``SYS_SYMLINK``) and ``readlink()`` (Vector 93 ``SYS_READLINK``).
2. **Transparent VFS Traversal**: Symbolic links are registered in the VFS symlink registry for transparent dereferencing up to depth 8. Hard links share the same inode, data extents and permissions; unlinking one name retains the data through the remaining names until the final link is removed.
3. **Atomic Unlink Separation**: Removing either a symbolic link or one hard link name unbinds only that directory entry without destroying the underlying data while other names or the symbolic target remain.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 10 12 63

   * - Option
     - Long Option
     - Description
   * - ``-s``
     - ``--symbolic``
     - Creates a hard link by default or a symbolic link with -s
   * - ``-f``
     - ``--force``
     - Removes existing destination files before establishing the link
   * - ``-v``
     - ``--verbose``
     - Prints link creation confirmations (``'link' -> 'target'``)
   * - ``-h``
     - ``--help``
     - Displays usage reference and exits with status 0

3. Usage Examples
=================

.. code-block:: bash

   # Create a hard link on EXT4 for a regular file:
   keira:/# ln /mnt/ext4/origin.txt /mnt/ext4/alias.txt
   keira:/# rm /mnt/ext4/origin.txt
   keira:/# cat /mnt/ext4/alias.txt

   # Create a symbolic link pointing to host resolution configuration:
   keira:/# ln -s /etc/hosts /tmp/hosts_link

   # Verify transparent target resolution:
   keira:/# cat /tmp/hosts_link
   127.0.0.1	localhost
   ::1		localhost
   10.0.2.15	keira

   # Force overwrite of an existing destination link with verbose output:
   keira:/# ln -sfv /bin/ls /tmp/my_ls
   '/tmp/my_ls' -> '/bin/ls'

   # Execute the target binary via the symbolic link:
   keira:/# /tmp/my_ls /etc
   hosts  hostname

   # Unlink the link without affecting the target:
   keira:/# rm /tmp/hosts_link

4. Technical Specifications
===========================

- **Source Path**: ``userland/coreutils/ln.c``
- **Binary Location**: ``/bin/ln``
- **System Call Invocations**: ``SYS_LINK`` (Vector 115), ``SYS_SYMLINK`` (Vector 92) and ``SYS_READLINK`` (Vector 93)
- **Privilege Level**: Ring 3 unprivileged
