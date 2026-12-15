.. SPDX-License-Identifier: GPL-2.0-only

Hierarchical Per-CPU Magazine-Style Slab Allocator
==================================================

The Keira Kernel Slab subsystem (``crates/mem/src/slab/``) provides a high-performance, low-latency object caching allocator for fixed-size kernel descriptors (``task_struct``, ``inode_cache``, ``file_desc_cache``, ``vma_cache`` and ``dentry_cache``). Based on Jeff Bonwick's magazine-layer caching architecture and integrated with compile-time Epoch-Based Reclamation (EBR), it eliminates lock contention across symmetric multiprocessing (SMP) CPU cores, enabling :math:`O(1)` zero-lock, zero-atomic allocations and deallocations.

1. Architectural Overview
=========================

.. code-block:: text

   graph TD
       subgraph CoreDepot ["Per-CPU Magazine Depot (per core)"]
           Active["Active Magazine<br/><i>32 Object Pointers</i>"]
           Backup["Backup Magazine<br/><i>32 Object Pointers</i>"]
           Active <-->|Local Pointer Swap| Backup
       end

       subgraph CentralDepot ["Central Global Depot"]
           FullMags["Full Stack (64 Mags)"]
           EmptyMags["Empty Stack (64 Mags)"]
           DepotLock["IrqSpinLock (Rank: Heap)"]
       end

       subgraph SlabBackend ["Slab Backend & Physical Heap"]
           SlabFree["Slab Free List (AtomicPtr)"]
           Heap["Kernel Heap Segregated Arena"]
           EBR["Epoch-Based Reclamation"]
       end

       CoreDepot -->|Fast Path: Pop/Push| Active
       Backup <-->|Depot Exchange| CentralDepot
       CentralDepot -->|Refill when depleted| SlabFree
       SlabFree --> Heap
       SlabFree --> EBR

2. Core Architectural Layers
============================

A. Jeff Bonwick's Magazine Container (crates/mem/src/slab/magazine.rs)
--------------------------------------------------------------------------

A ``Magazine`` represents a contiguous array of pre-allocated raw object pointers:

.. code-block:: rust

   pub const MAGAZINE_CAPACITY: usize = 32;

   pub struct Magazine {
       pub objects: [*mut u8; MAGAZINE_CAPACITY],
       pub rounds: usize,
   }

* **LIFO Discipline**: Pushing and popping pointers operates in Last-In First-Out order. The most recently deallocated object is the first to be reallocated, maximizing L1 data cache warmth.
* **:math:`O(1)` Complexity**: A single array index modification without atomic CAS or memory bus barriers.

B. Per-CPU Depot (crates/mem/src/slab/magazine.rs)
---------------------------------------------------------

Each processor core manages private ``active`` and ``backup`` magazines:

.. code-block:: rust

   pub struct CpuDepot {
       active: Magazine,
       backup: Magazine,
       alloc_hits: AtomicUsize,
       free_hits: AtomicUsize,
       exchanges: AtomicUsize,
   }

* **Fast-Path Allocation**:

  1. Pop from local ``active`` magazine (:math:`O(1)`, zero locks).
  2. If ``active`` is empty and ``backup`` is non-empty, swap pointers locally.
  3. If both are empty, exchange ``backup`` with the Central Global Depot.
  4. If the depot is depleted, refill the active magazine from the slab backend.

* **Fast-Path Deallocation**:

  1. Push pointer into local ``active`` magazine (:math:`O(1)`, zero locks).
  2. If ``active`` is full and ``backup`` is non-full, swap pointers locally.
  3. If both are full, exchange ``backup`` with the Central Global Depot.

* **Transparent Cross-CPU Deallocation**: If Core :math:`A` frees an object originally allocated by Core :math:`B`, Core :math:`A` pushes the object directly into its own local active magazine. No remote inter-processor interrupts (IPIs) or remote spinlocks are required.

C. Central Global Depot (crates/mem/src/slab/magazine.rs)
---------------------------------------------------------------

The ``GlobalDepot`` mediates magazine exchanges between CPU cores:

.. code-block:: rust

   pub const DEPOT_CAPACITY: usize = 64;

   pub struct GlobalDepot {
       full_stack: [Option<Magazine>; DEPOT_CAPACITY],
       full_count: usize,
       empty_stack: [Option<Magazine>; DEPOT_CAPACITY],
       empty_count: usize,
       lock: IrqSpinLock,
   }

* **Amortized Lock Contention**: The central depot lock is acquired only once every 32 allocations or deallocations, reducing SMP lock contention by 32x.
* **EBR Protection**: All depot exchanges are executed within an active epoch pin (``keira_core::sync::ebr::pin()``).

D. Hierarchical Cache Manager (crates/mem/src/slab/cache.rs)
--------------------------------------------------------------------

The ``KmemCache`` orchestrates per-CPU depots, global depot pools and heap refills:

.. code-block:: rust

   pub struct KmemCache {
       name: &'static str,
       obj_size: usize,
       align: usize,
       cpu_depots: [CpuDepot; MAX_CPU_CORES],
       cpu_locks: [IrqSpinLock; MAX_CPU_CORES],
       global_depot: GlobalDepot,
       slab_lock: IrqSpinLock,
       slab_free_list: AtomicPtr<u8>,
       allocated_count: AtomicUsize,
       total_count: AtomicUsize,
   }

3. Pre-Allocated Static Kernel Caches
=====================================

Keira instantiates five primary static caches for critical kernel data structures:

.. list-table::
   :header-rows: 1
   :widths: 16 18 11 10 49

   * - Cache Constant
     - Cache Name
     - Object Size
     - Alignment
     - Purpose
   * - ``TASK_CACHE``
     - ``task_struct``
     - 512 bytes
     - 16 bytes
     - Process Control Blocks, context registers and credentials
   * - ``INODE_CACHE``
     - ``inode_cache``
     - 256 bytes
     - 16 bytes
     - Filesystem metadata and block extent mappings
   * - ``FD_CACHE``
     - ``file_desc_cache``
     - 64 bytes
     - 16 bytes
     - Process file descriptor table entries
   * - ``VMA_CACHE``
     - ``vma_cache``
     - 128 bytes
     - 16 bytes
     - Virtual memory area ranges and protection flags
   * - ``DENTRY_CACHE``
     - ``dentry_cache``
     - 128 bytes
     - 16 bytes
     - VFS directory entry cache descriptors

4. Cache Reaping & Reclamation
==============================

When the physical memory manager detects memory pressure, it invokes ``reap()``:

1. **CPU Depot Flush**: Drains ``active`` and ``backup`` magazines across all SMP cores.
2. **Central Depot Drain**: Drains all buffered full magazines from ``GlobalDepot``.
3. **Slab Free List Reclamation**: Returns pre-carved objects back to the kernel heap via ``kfree``.
4. **Counter Balancing**: Decrements ``total_count`` to ensure exact memory accounting.

5. C ABI Compatibility
======================

For interoperation with userland utilities and C subsystems, ``KmemCache`` exposes standard C functions:

* ``kmem_cache_create(name, obj_size, align) -> KmemCache``
* ``kmem_cache_alloc(cache: *const KmemCache) -> *mut u8``
* ``kmem_cache_free(cache: *const KmemCache, ptr: *mut u8)``
