.. SPDX-License-Identifier: GPL-2.0-only

Fast Userspace Mutex Engine (futex)
===================================

Architecture & Design
---------------------

Keira implements Linux-compatible fast userspace mutex primitives in ``crates/ipc/src/futex/hash.rs``, serving as the foundational synchronization primitive for userspace pthread mutexes, condition variables and barriers.

Futex Operation Modes
---------------------

Invoked via ``sys_futex`` (Syscall 67), the engine coordinates sleep and wake operations using a global hashed bucket table:

* ``FUTEX_WAIT``: Compares the 32-bit integer value at user virtual address ``uaddr`` with expected value ``val``. If ``*uaddr == val``, the calling task atomically enqueues onto the hash bucket wait queue and transitions to ``TaskState::Blocked``. If ``*uaddr != val``, the call immediately returns ``-EAGAIN`` without blocking.
* ``FUTEX_WAKE``: Wakes up to ``val`` tasks currently waiting on the hash bucket associated with user virtual address ``uaddr``. Awakened tasks transition to ``TaskState::Ready`` and are pushed onto the per-core runqueue.

Hash Bucket Table & Concurrency
-------------------------------

To minimize lock contention during high-concurrency multi-threaded workloads, the futex registry partitions virtual addresses into 64 distinct bucket queues using a Murmur3-inspired hash function. Each bucket is protected by an independent ticket spinlock, allowing threads operating on distinct mutexes to execute concurrently across multi-core SMP processors.
