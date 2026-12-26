.. SPDX-License-Identifier: GPL-2.0-only

test_abi Kernel ABI Test Suite
==============================

Comprehensive Ring 3 test suite verifying that kernel system calls behave strictly according to POSIX specifications and that CPU hardware traps are securely contained.

1. Invocation
=============

.. code-block:: bash

   run /bin/test_abi

2. Test Verification Modules
============================

1. **Process Lifecycle & Credentials**: Validates ``fork``, ``execve``, ``waitpid``, ``getpid``, credential isolation (``UID``/``GID``) and PID 0 orphan reparenting.
2. **Memory Boundary & VMM**: Validates ``sbrk`` heap expansion, dual-tier allocation (``mmap``/``munmap``), Copy-on-Write (COW) page isolation, file-backed persistence and anonymous page swap-out/swap-in via ``madvise(MADV_PAGEOUT)``.
3. **Virtual Filesystem & Descriptors**: Validates ``open``, ``read``, ``write``, ``close``, ``lseek``, buffered stream I/O, ``/dev/tty``, file locking, ``dup``/``dup2`` descriptor targeting and EXT4 hard link creation plus unlink retention.
4. **IPC & Network Engines**: Validates anonymous inter-process pipes, BSD stream sockets and asynchronous event notifications. ProcFS coverage also checks ``/proc/cgroups`` hierarchy telemetry.
5. **Hardware Fault Containment**: Ensures ``#UD`` (Illegal Instruction) converts to ``SIGILL``, ``#DE`` (Divide by Zero) converts to ``SIGFPE`` and ``#PF`` (Page Fault) converts to ``SIGSEGV`` without kernel panic.
6. **Stress & Boundary Injections**: Validates cross-architecture high-pointer rejections (``EFAULT``), stack canary protections (``__stack_chk_guard``) and out-of-bounds syscall handling.
