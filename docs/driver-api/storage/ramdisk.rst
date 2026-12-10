.. SPDX-License-Identifier: GPL-2.0-only

Memory-Backed Block Storage Driver (RAM Disk)
=============================================

Overview & Implementation
-------------------------

The RAM disk storage driver in ``crates/io/src/storage/ramdisk.rs`` creates high-speed virtual block devices backed entirely by contiguous physical memory frames. It serves as temporary scratch storage and benchmarking harness.

Block Device Abstraction
------------------------

* **Device Descriptor**: ``RamBlockDevice`` (device name ``"ram0"``) implements ``BlockDevice`` with 512-byte sectors (8 sectors per 4 KiB frame).
* **Storage Allocation**: Tracks up to 1024 physical 4 KiB frames (``MAX_RAMDISK_FRAMES = 1024``) in its ``frames`` array.
* **Zero-Overhead Transfer**: ``read_sector`` and ``write_sector`` translate sector indices to frame offsets and perform direct ``core::ptr::copy_nonoverlapping`` memory copies, avoiding storage controller DMA setup and interrupt delays.
