.. SPDX-License-Identifier: GPL-2.0-only

POSIX Threads & Synchronization Interface (pthread)
===================================================

Threading Subsystem Overview
----------------------------

The POSIX threads implementation in ``userland/libc/src/pthread/`` provides lightweight multi-threading for Ring 3 applications on both ``x86_64`` and ``i686``, backed by kernel system calls.

On ``x86_64``, each thread runs on its own kernel stack with a shared page-table address space (``CLONE_VM``). On ``i686``, where hardware paging is disabled, threads share the owning process's flat-memory snapshot slot (``Task.mem_slot``) while the scheduler swaps process images on context switch. Both architectures execute the full :doc:`../binaries/diagnostics-and-testing/test-threads` concurrent test battery.

Core Threading Functions
------------------------

* ``pthread_create(thread, attr, start_routine, arg)``: Allocates a new user stack and invokes ``SYS_CLONE_THREAD`` (Syscall 41) with flags ``CLONE_VM | CLONE_FS | CLONE_FILES | CLONE_SIGHAND | CLONE_THREAD | CLONE_PARENT_SETTID | CLONE_CHILD_CLEARTID``.
* ``pthread_join(thread, retval)``: Waits for thread termination using ``sys_futex`` and reclaims stack memory.
* ``pthread_exit(retval)``: Terminates the calling thread, waking joining threads via futex wakeups.

Mutex & Synchronization Primitives
----------------------------------

Mutexes (``pthread_mutex_t``) use fast userspace atomic compare-and-swap (CAS) operations. When contention occurs, threads sleep in the kernel via ``sys_futex(FUTEX_WAIT)`` and are awakened by ``pthread_mutex_unlock()`` via ``sys_futex(FUTEX_WAKE)``.
