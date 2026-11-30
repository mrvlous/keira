.. SPDX-License-Identifier: GPL-2.0-only

Dynamic Memory Heap & Block Management
======================================

Two-Tier Heap Allocator Architecture
------------------------------------

The heap allocator in ``userland/libc/src/mem/`` implements a high-performance, two-tiered memory allocation engine:

1. **Tier 1 (Large Allocations > 128 KiB)**: Large allocation requests bypass the process heap entirely and are satisfied using anonymous memory mappings via ``sys_mmap`` (Syscall 20).
2. **Tier 2 (Small & Medium Allocations)**: Requests below 128 KiB are carved out of the process heap managed via ``sys_brk`` (Syscall 45).

Block Headers & Heap Integrity
------------------------------

Every heap block is preceded by a 32-byte ``BlockHeader``:

* **Magic Canary (``HEAP_MAGIC = 0x5A4B4549``)**: Guard word verifying block integrity and detecting heap buffer overflows.
* **Contiguous Block Coalescing**: Adjacent free blocks are merged automatically during ``free()``, combating heap fragmentation.
* **16-Byte Alignment**: Payloads are strictly aligned to 16-byte boundaries (``ALIGN16``) to satisfy SIMD and AVX instruction alignment contracts.
