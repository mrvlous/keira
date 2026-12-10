.. SPDX-License-Identifier: GPL-2.0-only

Fast Userspace Mutex Engine (futex)
===================================

Architecture & Design
---------------------

Keira implements Linux-compatible fast userspace mutex primitives in ``crates/ipc/src/futex/hash.rs``, serving as the foundational synchronization primitive for userspace pthread mutexes, condition variables and barriers.

Futex Operation Modes
---------------------

Invoked via ``sys_futex`` (Syscall 40), the engine coordinates sleep, wake and requeue operations using the global ``FUTEX_TABLE`` waiter array:

* ``FUTEX_WAIT`` (0): Registers the calling task in ``FUTEX_TABLE`` for user virtual address ``uaddr`` with expected value ``val`` and full bitset ``0xFFFFFFFF`` via ``futex_wait``.
* ``FUTEX_WAKE`` (1): Wakes up to ``val`` tasks currently waiting on ``uaddr`` via ``futex_wake``.
* ``FUTEX_REQUEUE`` (3): Moves up to ``val`` waiters queued on ``uaddr`` to ``uaddr2`` via ``futex_requeue``.

Waiter Table & Capacity
-----------------------

The futex subsystem in ``crates/ipc/src/futex/hash.rs`` and ``crates/ipc/src/futex/wait.rs`` maintains a fixed-size ``FUTEX_TABLE`` of 16 ``FutexWaiter`` slots (``MAX_FUTEX_WAITERS``), tracking cumulative wait, wake and requeue counters alongside per-waiter ``uaddr``, ``val``, ``pid`` and ``bitset`` state.
