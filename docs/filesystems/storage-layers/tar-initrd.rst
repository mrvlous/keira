.. SPDX-License-Identifier: GPL-2.0-only

TAR Boot RAM Disk (initrd) Reader
=================================

Boot-Time Root Filesystem Loading
---------------------------------

During early bootstrap, the Multiboot2 bootloader passes an uncompressed POSIX USTAR archive in physical memory. The initrd parser in ``crates/fs/src/tar/reader.rs`` validates and mounts this archive as the initial read-only filesystem before persistent block storage is mounted.

USTAR Header Format & Parsing
-----------------------------

Every archived file is preceded by a standardized 512-byte USTAR header:

.. list-table::
   :header-rows: 1
   :widths: 15 15 70

   * - Offset
     - Size
     - Description & Field Semantics
   * - ``0x000``
     - 100 bytes
     - Relative file path and name (ASCII string).
   * - ``0x064``
     - 8 bytes
     - POSIX file mode permissions (octal string).
   * - ``0x06C``
     - 8 bytes
     - Numeric User ID of owner (octal string).
   * - ``0x074``
     - 8 bytes
     - Numeric Group ID of owner (octal string).
   * - ``0x07C``
     - 12 bytes
     - File payload length in bytes (octal string).
   * - ``0x088``
     - 12 bytes
     - Last modification timestamp (octal string).
   * - ``0x094``
     - 8 bytes
     - Header checksum over all 512 bytes with checksum field blanked.
   * - ``0x09C``
     - 1 byte
     - Type flag (``'0'`` or ``\0`` for regular file, ``'5'`` for directory).
   * - ``0x101``
     - 6 bytes
     - Magic identifier (``"ustar\0"``).

Memory Safety & Alignment Invariants
------------------------------------

1. **Boundary Validation**: The parser calculates payload end offsets using checked arithmetic, rejecting corrupt archives whose entries extend beyond the physical RAM boundaries reported by GRUB.
2. **512-Byte Record Alignment**: File content lengths are rounded up to the nearest 512-byte sector boundary to locate subsequent headers.
3. **Double Null Termination**: Two consecutive 512-byte blocks containing zero bytes denote the end of the archive, cleanly stopping parser iteration.
