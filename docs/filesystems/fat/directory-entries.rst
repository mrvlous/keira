.. SPDX-License-Identifier: GPL-2.0-only

FAT Directory Entries & 8.3 Name Encoding
=========================================

Overview & Format
-----------------

The FAT filesystem driver in ``crates/fs/src/fat`` manages FAT12, FAT16 and FAT32 partitions. Directory tables consist of fixed 32-byte directory entry records:

.. list-table::
   :header-rows: 1
   :widths: 15 15 70

   * - Offset
     - Size
     - Description & Field Semantics
   * - ``0x00``
     - 8 bytes
     - Primary file name (ASCII uppercase, space-padded).
   * - ``0x08``
     - 3 bytes
     - File extension (ASCII uppercase, space-padded).
   * - ``0x0B``
     - 1 byte
     - Attribute bitmask (Read-Only, Hidden, System, Volume ID, Directory, Archive).
   * - ``0x14``
     - 2 bytes
     - High 16 bits of starting cluster number (FAT32 only; 0 on FAT12/16).
   * - ``0x16``
     - 4 bytes
     - Timestamp: 16-bit creation/modification time and 16-bit date.
   * - ``0x1A``
     - 2 bytes
     - Low 16 bits of starting cluster number.
   * - ``0x1C``
     - 4 bytes
     - File payload length in bytes (32-bit unsigned integer).

Canonical Filename Normalization
--------------------------------

Keira automatically normalizes filenames during path resolution:

1. **Case Normalization**: Case-insensitive matching accepts lowercase paths (e.g. ``/bin/cat.elf``) and maps them to standard 8.3 uppercase on-disk directory entries (``CAT     ELF``).
2. **Deletion Marker**: When a file is removed via ``remove_entry()``, the driver overwrites the first character of the filename with ``0xE5``, designating the 32-byte entry as free for recycling.
3. **End-of-Directory Marker**: Encountering ``0x00`` in the first byte indicates that all remaining slots in the cluster are unallocated, terminating linear searches early.
