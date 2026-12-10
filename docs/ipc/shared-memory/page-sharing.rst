.. SPDX-License-Identifier: GPL-2.0-only

POSIX Shared Memory & Page Sharing
==================================

Overview & Virtual Memory Integration
-------------------------------------

Keira implements System V and POSIX shared memory primitives within ``crates/ipc/src/shm``, allowing multiple processes to map identical physical memory frames into distinct virtual address spaces.

Shared Memory Lifecycle
-----------------------

Shared memory coordination proceeds across three system call vectors:

* ``sys_shmget`` (Syscall 28): Allocates or retrieves a shared memory segment identifier for a given IPC key and size.
* ``sys_shmat`` (Syscall 29): Maps the designated physical frames into the calling process's virtual memory map at an aligned page address.
* ``sys_shm_sem`` (Syscall 75): Multiplexes shared memory and semaphore management operations via command codes ``SHM_CMD_INFO`` (1), ``SHM_CMD_GET`` (2), ``SHM_CMD_AT`` (3), ``SHM_CMD_DT`` (4), ``SHM_CMD_RM`` (5) and ``SEM_CMD_RM`` (6).

Memory Coherency & Safety Invariants
------------------------------------

1. **Hardware W^X Integrity**: Shared segments are mapped strictly as Read-Only (``PAGE_USER | PAGE_PRESENT``) or Read-Write (``PAGE_USER | PAGE_WRITABLE | PAGE_PRESENT | PAGE_NO_EXECUTE``). Simultaneous write and execute permissions are rejected.
2. **Reference Counting**: Backing physical frames maintain an atomic attachment counter. Frames are freed to the buddy allocator only when the reference counter decrements to zero following destruction requests.
3. **Fault-Safe Isolation**: Segment boundaries are enforced per virtual memory area (VMA). Accesses beyond segment capacity trigger hardware page faults safely trapped to ``SIGSEGV``.
