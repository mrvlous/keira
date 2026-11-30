.. SPDX-License-Identifier: GPL-2.0-only

Shared Memory Segments & IPC Tables
===================================

Internal Kernel Data Structures
-------------------------------

The shared memory manager organizes active memory regions within a global registry:

.. code-block:: rust

   pub struct ShmSegment {
       pub id: usize,
       pub key: i32,
       pub size: usize,
       pub frames: [u64; MAX_SHM_PAGES],
       pub frame_count: usize,
       pub creator_pid: usize,
       pub attach_count: usize,
       pub marked_for_deletion: bool,
   }

Kernel Registration Limits
--------------------------

* **Maximum Active Segments**: 32 concurrent shared memory segments across the system.
* **Maximum Segment Size**: 4 MiB (1024 physical 4 KiB frames).
* **Identifier Generation**: Deterministic non-zero IDs assigned monotonically from an atomic counter.

When a process calls ``fork()``, active shared memory mappings are marked for inheritance without triggering Copy-on-Write (CoW), preserving concurrent read-write semantics between parent and child processes.
