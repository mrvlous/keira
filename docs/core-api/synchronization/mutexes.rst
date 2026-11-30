.. SPDX-License-Identifier: GPL-2.0-only

Mutual Exclusion Primitives & Futex Engine
==========================================

Kernel Sleepable Mutexes & Userspace Futexes
--------------------------------------------

Keira provides two complementary mutual exclusion paradigms: in-kernel sleepable mutexes for Ring 0 threads and fast userspace mutexes (futexes) for Ring 3 tasks:

Kernel Sleepable Mutex Architecture
-----------------------------------

Unlike busy-waiting spinlocks, kernel sleepable mutexes allow the calling thread to yield the processor when contention occurs:

1. **Fast-Path Atomic Acquisition**: An uncontended lock is acquired with a single atomic compare-and-swap (CAS) instruction without descheduling or invoking the scheduler.
2. **Slow-Path Sleep Descheduling**: When contention is detected, the current task attaches itself to the mutex wait queue, transitions to ``TaskState::Blocked`` and invokes the scheduler to yield the CPU core to other runnable threads.
3. **Priority Inversion Protection**: Implements basic priority inheritance to ensure high-priority threads waiting on a mutex boost the execution priority of the lock holder until release.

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
