.. SPDX-License-Identifier: GPL-2.0-only

Device Nodes & Peripheral Character Special Files
=================================================

Virtual Device Filesystem Layout
--------------------------------

The device filesystem (DevFS mounted at ``/dev``) exposes hardware devices and standard character pseudo-devices through unified VFS path nodes:

Standard Character & Pseudo Devices
-----------------------------------

.. list-table::
   :header-rows: 1
   :widths: 20 20 60

   * - Path
     - Major/Minor
     - Semantics & Device Role
   * - ``/dev/null``
     - (1, 3)
     - Discards all written data; returns 0 (EOF) on reads.
   * - ``/dev/zero``
     - (1, 5)
     - Provides an infinite stream of zero bytes (``\0``).
   * - ``/dev/random``
     - (1, 8)
     - Cryptographic true hardware entropy harvested from CPU timing jitter.
   * - ``/dev/urandom``
     - (1, 9)
     - Non-blocking cryptographic pseudorandom bytes.
   * - ``/dev/tty``
     - (5, 0)
     - Controlling terminal stream for current process group.
   * - ``/dev/fb0``
     - (29, 0)
     - Linear graphical framebuffer memory window.

Storage Block Devices
---------------------

* ``/dev/sda``: Primary master IDE/ATA storage block device.
* ``/dev/sdb``: Secondary IDE storage device hosting EXT4 persistent filesystem.
* ``/dev/ahci0``: Primary AHCI SATA solid-state or hard drive controller.
