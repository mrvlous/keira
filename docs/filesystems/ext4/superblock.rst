.. SPDX-License-Identifier: GPL-2.0-only

EXT4 Filesystem Superblock & Extents
====================================

Keira incorporates a full read-write EXT4 driver (``crates/fs/src/ext4/``) capable of probing SATA AHCI drives (``/dev/sdb`` -> ``ahci1`` mounted on ``/mnt/ext4``), parsing on-disk superblocks, managing block group descriptors and persisting writes through the unified page cache.

1. EXT4 Superblock Architecture
===============================

Located at byte offset ``1024`` from partition start:

* **Magic Number**: ``0xEF53`` at offset ``0x38``.
* **Block Size**: :math:`1024 \times 2^{\text{s\_log\_block\_size}}` (typically 4096 bytes).
* **Blocks Per Group**: Determines block group boundaries across the disk.
* **Inodes Per Group**: Number of inode table entries per block group descriptor.

2. Extent Tree Traversal
========================

EXT4 replaces indirect block pointers with extent trees for high-speed linear data streaming. An inode's ``i_block[0..14]`` contains an ``Ext4ExtentHeader`` (``crates/fs/src/ext4/inode.rs``):

.. code-block:: text

   +-------------------------------------------------------+
   | Ext4ExtentHeader (magic=0xF30A, entries, max, depth)  |
   +-------------------------------------------------------+
   | Index Node (depth > 0)    | or Leaf Extent (depth == 0)
   | - Logical Block (32-bit)  |    - Logical Block (32-bit)
   | - Physical Leaf Block     |    - Block Count (16-bit)
   |                           |    - Physical Block (48-bit)
   +---------------------------+---------------------------+

Leaf extents describe contiguous runs of up to 32,768 physical blocks with zero metadata overhead. During page writeback, data blocks are written and barrier-flushed before `map_existing_block_disk()` publishes the extent in the on-disk inode, preserving an ordered data-before-metadata invariant across sync and crash-consistency checks. Block-level metadata updates, bitmap scans and extent splits acquire 4 KiB buffers from a 16-slot static ``Ext4ScratchBlock`` pool (``acquire_scratch_block()``) instead of placing 4 KiB arrays on per-task kernel stacks.
