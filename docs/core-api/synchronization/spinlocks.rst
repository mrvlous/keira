.. SPDX-License-Identifier: GPL-2.0-only

Spinlocks & Interrupt-Safe Synchronization
==========================================

Subsystem Architecture
----------------------

Low-level concurrency in Keira is coordinated using atomic spinlocks, interrupt-safe lock wrappers and Epoch-Based Reclamation (EBR) implemented in ``crates/core/src/sync/``:

Synchronization Primitives
--------------------------

1. **Spinlock (``SpinLock``)**:
   Uses an atomic ``AtomicBool`` with ``compare_exchange_weak`` (acquire/release memory ordering) and ``core::hint::spin_loop()`` (``PAUSE`` on x86/x86_64) to minimize cache bus contention across SMP cores.

2. **Interrupt-Safe Spinlock (``IrqSpinLock`` / ``IrqSpinLockGuard``)**:
   Saves ``RFLAGS``/``EFLAGS`` and disables local processor interrupts (``cli``) before acquiring the inner ``SpinLock``, restoring prior interrupt state when the RAII guard drops. This prevents deadlocks when an interrupt handler touches a lock already held on the same CPU core.

3. **Data-Owning Mutex Wrappers (``SpinMutex<T>`` / ``IrqMutex<T>``)**:
   Wrap protected inner data inside safe Rust RAII guards (``SpinMutexGuard`` and ``IrqMutexGuard``), guaranteeing mutual exclusion and unconditional lock release on scope exit.

Lock Ordering & Deadlock Prevention
-----------------------------------

To systematically prevent deadlock cycles in multi-core SMP environments, Keira defines hierarchical acquisition ranks in ``crates/core/src/sync/ordering.rs``:

.. list-table::
   :header-rows: 1
   :widths: 24 16 60

   * - Lock Rank
     - Value
     - Protected Subsystem
   * - ``LockRank::None``
     - 0
     - Unranked lock without hierarchy constraints
   * - ``LockRank::Pmm``
     - 1
     - Physical Memory Manager (PMM) allocation locks
   * - ``LockRank::Heap``
     - 2
     - Kernel heap allocator locks
   * - ``LockRank::Scheduler``
     - 3
     - Task scheduler and runqueue locks
   * - ``LockRank::Vfs``
     - 4
     - Virtual File System (VFS) and inode locks
