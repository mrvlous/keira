.. SPDX-License-Identifier: GPL-2.0-only

Process Credentials & Access Boundaries
=======================================

Security & Credential Architecture
----------------------------------

Keira enforces filesystem safety and process boundary isolation through POSIX-compliant Discretionary Access Control (DAC), real and effective credential models and Ring 3 privilege isolation:

Credential Model & User Identification
--------------------------------------

Each process task control block tracks independent security identifiers:

* **Real User ID (``ruid``)** / **Real Group ID (``rgid``)**: Identifies the actual owner of the calling process.
* **Effective User ID (``euid``)** / **Effective Group ID (``egid``)**: Determines access rights and permissions when opening files, binding to privileged ports (< 1024) or signaling other processes.
* **Saved User ID (``suid``)** / **Saved Group ID (``sgid``)**: Enables setuid binaries to temporarily drop privileges and reclaim them later.

Privileged Operations & Capabilities
------------------------------------

* Processes with ``euid == 0`` (root) bypass standard DAC read, write and execute checks.
* Root processes may mount or unmount filesystems (``sys_mount`` / ``sys_umount``), configure network interfaces (``sys_ioctl``), insert or remove kernel modules (``sys_init_module`` / ``sys_delete_module``) and reboot the machine (``sys_reboot``).
* Non-root processes attempting privileged system calls receive ``EPERM`` (Operation not permitted).

VFS Node Kinds & Inode Types
----------------------------

Each VFS inode distinguishes file types and access characteristics:

* **Regular File**: Byte-stream storage on FAT16, EXT4 or Initrd backends.
* **Directory**: Hierarchical path container with cluster or record resolution.
* **Character Device**: Streaming hardware endpoints under ``/dev/`` (e.g. ``tty``, ``urandom``).
* **Block Device**: Block-addressed storage volumes exposed under ``/dev/`` (e.g. ``sda`` for ``ahci0`` FAT16 and ``sdb`` for ``ahci1`` EXT4).
* **Pseudo-Nodes**: Dynamic kernel state telemetry endpoints under ``/proc/`` (e.g. ``uptime``, ``meminfo``).
