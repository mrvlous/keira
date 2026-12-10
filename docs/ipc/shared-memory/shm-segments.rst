.. SPDX-License-Identifier: GPL-2.0-only

Shared Memory Segments & IPC Tables
===================================

Internal Kernel Data Structures
-------------------------------

The shared memory manager organizes active memory regions within the global ``SHM_TABLE`` registry in ``crates/ipc/src/shm/manager.rs``:

.. code-block:: rust

   pub struct ShmSegment {
       pub id: u32,
       pub key: u32,
       pub size_bytes: usize,
       pub phys_frame: u64,
       pub attach_count: u32,
       pub owner_pid: u32,
       pub in_use: bool,
   }

Kernel Registration Limits
--------------------------

* **Maximum Active Segments**: 4 concurrent shared memory segments in ``SHM_TABLE`` (``[ShmSegment; 4]``) and 4 counting semaphores in ``SEM_TABLE`` (``[Semaphore; 4]``).
* **Backing Frame Mapping**: Newly created segments allocate contiguous physical frame offsets anchored at ``0x70000000 + (id * 0x1000)``.
* **Slot Allocation**: Segments are allocated from free slots (``in_use == false``) with 0-based ``id`` identifiers.

When a process calls ``fork()``, active shared memory mappings are marked for inheritance without triggering Copy-on-Write (CoW), preserving concurrent read-write semantics between parent and child processes.
