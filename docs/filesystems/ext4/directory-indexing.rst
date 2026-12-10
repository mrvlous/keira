.. SPDX-License-Identifier: GPL-2.0-only

EXT4 Directory Indexing & Namespace Architecture
================================================

Directory Entry Formats
-----------------------

Directories in EXT4 are stored as specialized files containing variable-length directory entries modeled by ``Ext4DirEntry`` in ``crates/fs/src/ext4/dir.rs``:

.. code-block:: text

   +----------------+----------------+----------------+----------------+
   | inode (32-bit) | rec_len (16-b) | name_len (8-b) | file_type (8-b)|
   +----------------+----------------+----------------+----------------+
   | filename characters (variable, null-padded to 4-byte boundary)    |
   +-------------------------------------------------------------------+

Directory Traversal & Lookup
----------------------------

1. **Linear Block Traversal**: For standard directories spanning few blocks, lookup operations traverse sequential entries in each 4 KiB block. Unused space between entries is tracked by ``rec_len``, allowing in-place deletions and space recycling without immediate disk re-compaction.
2. **File Type Classification**: Supported directory entry file types correspond directly to standard POSIX types:

   * ``EXT4_FT_REG_FILE`` (1): Regular file.
   * ``EXT4_FT_DIR`` (2): Directory.
   * ``EXT4_FT_CHRDEV`` (3): Character device node.
   * ``EXT4_FT_BLKDEV`` (4): Block device node.
   * ``EXT4_FT_FIFO`` (5): Named FIFO pipe.
   * ``EXT4_FT_SOCK`` (6): UNIX domain socket.
   * ``EXT4_FT_SYMLINK`` (7): Symbolic link.

Page Cache Integration & Writeback
----------------------------------

Directory manipulations (such as ``ext4_create_dir`` and ``ext4_create_file``) stage modified directory blocks as dirty pages in the unified page cache. The kernel writeback daemon (``[kflushd]``) periodically flushes dirty directory blocks to storage, ensuring directory consistency while preventing synchronous I/O stalls on interactive shell operations.
