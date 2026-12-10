.. SPDX-License-Identifier: GPL-2.0-only

POSIX Standard General Utilities (stdlib)
=========================================

General Utilities Architecture
------------------------------

The ``stdlib`` module in ``userland/libc/src/stdlib/`` implements dynamic memory management, process termination, environment queries, string conversion and pseudo-random sequence generation (``userland/libc/include/stdlib.h``):

Dynamic Memory Allocator (malloc / free)
----------------------------------------

Userland heap allocation utilizes a two-level memory management architecture:

1. **Page-Level Kernel Sourcing**: When the application heap requires expansion, the allocator requests 4096-byte virtual pages from the kernel via ``sys_mmap`` (Syscall 20) or advances the break pointer via ``sys_brk`` (Syscall 12).
2. **Chunk-Level Free-List Allocator**: Segregated free-list buckets split backing pages into sized chunks with boundary tag header guards:

.. code-block:: c

   typedef struct block_header {
       size_t size;
       int is_free;
       struct block_header *next;
   } block_header_t;

* ``malloc(size)``: Allocates contiguous memory blocks aligned to architecture register boundaries.
* ``calloc(nmemb, size)``: Allocates zero-initialized memory blocks for arrays.
* ``realloc(ptr, size)``: Dynamically resizes existing heap blocks, copying existing contents when reallocation requires new memory locations.
* ``free(ptr)``: Returns memory chunks to the free list, coalescing adjacent free blocks to mitigate heap fragmentation.

Process Termination & Environment
---------------------------------

* ``exit(status)``: Flushes open stdio buffers, executes registered ``atexit`` callbacks and terminates the process via ``sys_exit`` (Syscall 2).
* ``abort()``: Raises ``SIGABRT`` to trigger immediate process termination and diagnostic containment.
* ``getenv(name)``: Searches the process environment array (``environ``) for matching key-value definitions.

Numeric Conversion & Mathematics
--------------------------------

* ``atoi(nptr)`` / ``atol(nptr)`` / ``strtol(nptr, endptr, base)``: Parses ASCII string representations into signed integer primitives, detecting base notation (octal, decimal and hexadecimal).
* ``rand()`` / ``srand(seed)``: Linear congruential pseudo-random generator producing deterministic sequences based on an initial seed.
