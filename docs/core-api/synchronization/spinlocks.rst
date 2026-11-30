.. SPDX-License-Identifier: GPL-2.0-only

Ticket Spinlocks & Interrupt-Safe Synchronization
=================================================

Subsystem Architecture
----------------------

Low-level concurrency in Keira is coordinated using ticket spinlocks and mutual exclusion wrappers implemented in ``crates/core/src/sync/``:

* **Fair Ticket Spinlocks**: Employs atomic fetch-and-add ticket distribution, guaranteeing FIFO lock acquisition order and eliminating thread starvation under heavy contention.
* **Interrupt-Safe Locks (``IrqMutex``)**: Automatically disables interrupts on the local processor core before acquiring the spinlock and restores previous interrupt flags upon release. This prevents deadlocks that arise when an interrupt handler attempts to acquire a spinlock already held by the interrupted thread.
* **SpinMutex Abstraction**: Wraps protected data inside a safe Rust RAII guard, ensuring locks are released unconditionally when guards exit scope.
