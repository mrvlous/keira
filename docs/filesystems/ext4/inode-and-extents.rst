.. SPDX-License-Identifier: GPL-2.0-only

EXT4 Inode Structure & Extent Tree Architecture
===============================================

Subsystem Overview
------------------

Keira incorporates a read-write implementation of the Linux EXT4 filesystem in ``crates/fs/src/ext4``. File data blocks are indexed using B+ tree extent maps rather than legacy indirect block pointers, providing superior fragmentation resistance and efficient representation of large contiguous allocations.

Extent Tree Layout & Hierarchy
------------------------------

EXT4 extents are organized as a hierarchical B+ tree stored directly inside the inode or spilled into allocated physical index blocks:

* **Extent Header (``Ext4ExtentHeader``)**: Identifies magic (``0xF30A``), entry count (``eh_entries``), capacity (``eh_max``) and tree depth (``eh_depth``).
* **Internal Index Nodes (``Ext4ExtentIdx``)**: Directs search operations to child leaf blocks for multi-level trees (depth :math:`\ge 1`).
* **Leaf Extent Nodes (``Ext4Extent``)**: Represents contiguous physical blocks allocated to contiguous file offsets.

.. list-table::
   :header-rows: 1
   :widths: 20 20 60

   * - Field
     - Size / Type
     - Description
   * - ``ee_block``
     - 32-bit unsigned
     - First logical file block number covered by this extent.
   * - ``ee_len``
     - 16-bit unsigned
     - Number of contiguous physical blocks (up to 32,768 blocks per extent).
   * - ``ee_start_hi``
     - 16-bit unsigned
     - High 16 bits of 48-bit physical block number.
   * - ``ee_start_lo``
     - 32-bit unsigned
     - Low 32 bits of 48-bit physical block number.

Extent Tree Balancing & Insertion
---------------------------------

When file write operations expand beyond existing extents (e.g., via ``ext4_write_file_offset``), the extent engine executes sorted insertion:

1. **Leaf Insertion**: Inodes initially accommodate up to 4 leaf extents in ``i_block``. If contiguous with an existing extent, length is coalesced without allocating extra nodes.
2. **Multi-Level Tree Growth**: When a leaf or index node reaches capacity, the engine splits it and promotes the root as needed, supporting multi-level extent trees (depth up to 5) with leaf and index nodes holding up to 340 entries each.

Ordered Writeback & Durability
------------------------------

Page writeback follows ordered data-before-metadata publication (`writeback_page_locked` in `crates/fs/src/ext4/ops.rs`):

1. Allocate the target physical block if absent and write the full 4 KiB data block.
2. Issue a device cache flush barrier (`ordered_data_barrier()`) so data reaches stable storage before any metadata references it; failures roll back newly allocated blocks.
3. Publish the extent mapping and inode size through `map_existing_block_disk()` and `write_inode_disk()`.
4. On `sync_filesystem()`/`fsync()`, flush dirty superblock counters and the block device cache so `e2fsck -fn` observes consistent allocation bitmaps, extents and directory entries.

`get_ext4_barrier_flushes()` counts completed barrier flushes for diagnostics and unit tests.

Hard Link Accounting
--------------------

Hard links add an additional directory entry referencing the same EXT4 inode and increment ``i_links_count``. Removing one name decrements the link count and frees the inode and extents only when the final link is removed. Directory hard links remain rejected to preserve acyclic hierarchy guarantees.
