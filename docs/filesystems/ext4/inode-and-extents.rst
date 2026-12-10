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
2. **Multi-Leaf Tree Splitting**: When leaf capacity is exhausted, the engine splits the root into an index node (depth 1) referencing up to 4 child index blocks, each holding up to 340 extents, accommodating large multi-megabyte files seamlessly.
