.. SPDX-License-Identifier: GPL-2.0-only

Device Nodes & Peripheral Character Special Files
=================================================

Virtual Device Filesystem Layout
--------------------------------

The device filesystem (DevFS mounted at ``/dev`` in ``crates/fs/src/dev/char.rs``) exposes hardware devices and standard character pseudo-devices through unified VFS path nodes:

Standard Character & Pseudo Devices
-----------------------------------

.. list-table::
   :header-rows: 1
   :widths: 20 15 65

   * - Path
     - Inode
     - Semantics & Device Role
   * - ``/dev/null``
     - 2
     - Discards all written data; returns 0 (EOF) on reads.
   * - ``/dev/zero``
     - 3
     - Provides an infinite stream of zero bytes (``\0``).
   * - ``/dev/random``
     - 4
     - Cryptographic hardware entropy harvested from CPU ``RDRAND`` / cycle jitter.
   * - ``/dev/urandom``
     - 5
     - Non-blocking cryptographic entropy stream.
   * - ``/dev/tty``
     - 6
     - Controlling terminal stream for current process group.
   * - ``/dev/ptmx``
     - 7
     - Pseudoterminal multiplexer master node.

Storage Block Devices
---------------------

* ``/dev/sda`` (Inode 8): Primary ATA/AHCI boot storage device (``ahci0``, FAT16 root image).
* ``/dev/sdb`` (Inode 9): Secondary AHCI storage device (``ahci1``) hosting the read-write EXT4 persistent filesystem.
