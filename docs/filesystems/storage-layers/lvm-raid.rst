.. SPDX-License-Identifier: GPL-2.0-only

Logical Volume Manager (LVM) & Software RAID
============================================

Storage Layer Abstraction
-------------------------

The storage virtualization layer in ``crates/fs/src/lvm/`` (exposed via ``sys_raid_lvm``, Syscall 74) provides volume aggregation and fault tolerance across raw physical block devices:

* **Physical Volumes (``PhysicalVolume``)**: Direct interface to underlying block devices such as ``/dev/sda`` with total and free capacity in MiB.
* **Volume Groups (``VolumeGroup``)**: Logical pools (e.g., ``vg_keira0``) that combine physical storage devices into a unified block allocation pool holding up to 4 logical volumes.
* **Logical Volumes (``LogicalVolume``)**: Virtual block partitions (e.g., ``lv_root``) carved out from a volume group, presenting storage regions to filesystems (such as ``fat16`` and ``ext4``).

Software RAID Topologies
------------------------

Keira provides modular software RAID descriptors (``RaidArray``) managed via ``LVM_CMD_RAID_STATUS`` (4) and ``LVM_CMD_RAID_SYNC`` (5):

1. **RAID 0 (Data Striping, ``level = 0``)**: Distributes storage across multiple physical disks for aggregate capacity and throughput.
2. **RAID 1 (Mirroring, ``level = 1``)**: Mirrors data across physical disks with synchronization tracking (``synced``) for redundancy against individual drive failure.
