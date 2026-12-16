.. SPDX-License-Identifier: GPL-2.0-only

Mutual Exclusion Primitives & Futex Engine
==========================================

Kernel Mutex Wrappers & Userspace Futexes
-----------------------------------------

Keira provides two complementary mutual exclusion paradigms: spinning RAII mutex wrappers (``SpinMutex<T>`` and ``IrqMutex<T>``) in ``crates/core/src/sync/mutex.rs`` for Ring 0 kernel state and fast userspace mutexes (futexes) for Ring 3 tasks:

Ring 0 Mutex Wrappers
---------------------

1. **``SpinMutex<T>``**: Wraps protected shared state with a ``SpinLock`` and returns a ``SpinMutexGuard<'_, T>`` that unlocks automatically on drop.
2. **``IrqMutex<T>``**: Saves local CPU interrupt flags (``cli``/``popf``) around the inner ``IrqSpinLock``, preventing single-CPU IRQ re-entrancy deadlocks.
3. **Contention Policy**: Both wrappers busy-wait using ``core::hint::spin_loop()`` without yielding the scheduler or sleeping. For sleepable kernel synchronization, drivers and subsystems use ``WaitQueueHead`` in ``crates/task/src/wait/``.

Fast Userspace Mutex (Futex) Engine
-----------------------------------

Futexes provide zero-syscall userland lock acquisition in uncontended cases, invoking the kernel only when thread contention requires sleep or wakeup:

.. code-block:: c

   int futex(int *uaddr, int op, int val, const struct timespec *timeout);

* ``FUTEX_WAIT``: If the value at ``*uaddr`` equals ``val``, the kernel transitions the calling task to sleep until awakened.
* ``FUTEX_WAKE``: Wakes up to ``val`` tasks blocked on ``uaddr``.

Kernel Wait Queue Hash Table
----------------------------

Implemented in ``crates/ipc/src/futex/``:

* The kernel maintains a global hash table of wait queues keyed by ``(Task.AddressSpace, uaddr_phys)``.
* Memory comparisons are atomic with respect to task descheduling, preventing sleep/wakeup lost update race conditions.
