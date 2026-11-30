.. SPDX-License-Identifier: GPL-2.0-only

Device Pseudo-Filesystem (DevFS)
================================

Subsystem Architecture
----------------------

DevFS (implemented in ``crates/fs/src/dev/`` and mounted at ``/dev``) provides dynamic device node management within the Virtual Filesystem layer without requiring static on-disk device files.

Device Node Registration & Dispatch
-----------------------------------

1. **Character Device Handlers**: Read and write requests to registered character nodes dispatch directly to driver hooks (such as serial UART buffers, random number generators and the VGA terminal discipline).
2. **Block Device Forwarding**: Path lookups targeting block nodes (such as ``/dev/sda`` and ``/dev/sdb``) forward I/O requests directly to the underlying block driver sector translation tables.
3. **Stat Metadata**: DevFS generates synthetic POSIX ``struct stat`` attributes on the fly, marking character devices with ``S_IFCHR`` (``0o020000``) and block devices with ``S_IFBLK`` (``0o060000``).
