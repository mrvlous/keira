.. SPDX-License-Identifier: GPL-2.0-only

Ticket Spinlocks & Interrupt-Safe Synchronization
=================================================

Subsystem Architecture
----------------------

Low-level concurrency in Keira is coordinated using fair ticket spinlocks, interrupt-safe mutex wrappers and Epoch-Based Reclamation (EBR) implemented in ``crates/core/src/sync/``:

Synchronization Primitives
--------------------------

1. **Fair Ticket Spinlocks (``TicketSpinlock``)**:
   Employs atomic fetch-and-add ticket distribution across modern multi-core SMP processors. Each CPU acquires an incremented serving ticket and spins until the current serving counter equals its assigned ticket, guaranteeing FIFO lock acquisition order and eliminating thread starvation under heavy contention.

2. **Raw Spinlocks (``RawSpinlock``)**:
   Provides a low-overhead atomic test-and-set spinlock with exponential backoff and CPU pause instructions (``PAUSE`` on x86/x86_64), mitigating cache bus thrashing across multi-socket systems.

3. **Interrupt-Safe Locks (``IrqMutex`` / ``IrqSpinlock``)**:
   Automatically disables interrupts on the local processor core before acquiring the spinlock and restores previous interrupt flags upon release. This prevents deadlocks that arise when an interrupt handler attempts to acquire a spinlock already held by the interrupted thread on the same CPU core.

4. **SpinMutex RAII Abstraction**:
   Wraps protected inner data inside a safe Rust RAII guard (``SpinLockGuard``), ensuring locks are released unconditionally when guards exit scope.

Lock Ordering & Deadlock Prevention
-----------------------------------

To systematically prevent deadlock cycles in multi-core SMP environments, Keira enforces strict compile-time and runtime lock ranking:

.. list-table::
   :header-rows: 1
   :widths: 20 20 60

   * - Lock Rank
     - Precedence
     - Protected Subsystem
   * - ``LockRank::Memory``
     - 10
     - Physical frame allocator, buddy allocator and slab freelists
   * - ``LockRank::Scheduler``
     - 20
     - Task control blocks, runqueues and waitqueues
   * - ``LockRank::Vfs``
     - 30
     - Inode table, directory cache and mount trees
   * - ``LockRank::Driver``
     - 40
     - Hardware device registers, DMA rings and transmit queues
