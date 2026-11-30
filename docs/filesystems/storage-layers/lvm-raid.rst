.. SPDX-License-Identifier: GPL-2.0-only

Logical Volume Manager (LVM) & Software RAID
============================================

Storage Layer Abstraction
-------------------------

The storage virtualization layer in ``crates/fs/src/storage`` provides volume aggregation and fault tolerance across raw physical block devices:

* **Physical Volumes (PV)**: Direct interface to underlying block devices such as IDE (``/dev/sda``), AHCI SATA (``/dev/ahci0``) or NVMe drives.
* **Volume Groups (VG)**: Logical pools that combine multiple physical storage devices into a unified block allocation pool.
* **Logical Volumes (LV)**: Virtual block devices carved out from a volume group, presenting standard block read/write interfaces to filesystems (such as FAT or EXT4).

Software RAID Topologies
------------------------

Keira provides modular software RAID drivers for data redundancy and high-throughput striping:

1. **Linear Spanning (JBOD)**: Appends storage blocks sequentially across multiple physical drives, presenting a single contiguous block device without striping overhead.
2. **RAID 0 (Data Striping)**: Interleaves 64 KiB block stripes across two or more physical disks, distributing I/O loads concurrently across multiple storage controllers.
3. **RAID 1 (Mirroring)**: Duplicates every write operation synchronously across two mirrored physical disks. Read requests are balanced round-robin across mirrors, ensuring continuous system operation in the event of an individual drive failure.
