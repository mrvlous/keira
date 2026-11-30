.. SPDX-License-Identifier: GPL-2.0-only

Memory-Backed Block Storage Driver (RAM Disk)
=============================================

Overview & Implementation
-------------------------

The RAM disk storage driver in ``crates/io/src/storage/ramdisk.rs`` creates high-speed virtual block devices backed entirely by contiguous physical memory frames. It serves as temporary scratch storage and benchmarking harness.

Block Device Abstraction
------------------------

* **Sector Sizing**: Standard 512-byte logical sectors.
* **Storage Allocation**: Allocated dynamically from the kernel's binary buddy allocator in order levels matching requested capacity.
* **Zero-Overhead Transfer**: Sector read and write operations translate to direct ``core::ptr::copy_nonoverlapping`` memory operations under a spinlock, avoiding storage controller DMA setup and interrupt delays.
