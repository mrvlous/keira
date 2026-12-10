.. SPDX-License-Identifier: GPL-2.0-only

POSIX Threads & Synchronization Interface (pthread)
===================================================

Threading Subsystem Overview
----------------------------

The POSIX threads implementation in ``userland/libc/src/pthread/`` provides lightweight multi-threading for Ring 3 applications, backed by kernel system calls:

Core Threading Functions
------------------------

* ``pthread_create(thread, attr, start_routine, arg)``: Allocates a new user stack and invokes ``SYS_CLONE_THREAD`` (Syscall 41) with flags ``CLONE_VM | CLONE_FS | CLONE_FILES | CLONE_SIGHAND | CLONE_THREAD``.
* ``pthread_join(thread, retval)``: Waits for thread termination using ``sys_futex`` and reclaims stack memory.
* ``pthread_exit(retval)``: Terminates the calling thread, waking joining threads via futex wakeups.

Mutex & Synchronization Primitives
----------------------------------

Mutexes (``pthread_mutex_t``) use fast userspace atomic compare-and-swap (CAS) operations. When contention occurs, threads sleep in the kernel via ``sys_futex(FUTEX_WAIT)`` and are awakened by ``pthread_mutex_unlock()`` via ``sys_futex(FUTEX_WAKE)``.
