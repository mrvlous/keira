.. SPDX-License-Identifier: GPL-2.0-only

test_select Freestanding Core Utility
=====================================

The ``test_select`` executable (``/bin/test_select``) is a freestanding Ring 3 test utility validating the POSIX ``select`` synchronous I/O multiplexing subsystem and Century-Plus Syscall 107 (``SYS_SELECT``).

1. Architectural Purpose
========================

In accordance with UNIX purity in Keira ``v0.11.0`` (introduced in ``v0.8.0``), synchronous select multiplexing verification is implemented as a freestanding unprivileged Ring 3 binary:

1. **Ring 3 Privilege Isolation**: Executes entirely in unprivileged Ring 3, invoking Syscall 107 (``SYS_SELECT``) through the libc wrapper ``select()``.
2. **Bitmask Manipulation Verification**: Validates canonical ``fd_set`` bitmask operations (``FD_ZERO``, ``FD_SET``, ``FD_CLR``, ``FD_ISSET``) across read, write and exception descriptor sets.
3. **Multi-Descriptor Routing**: Verifies accurate event demultiplexing across multiple open pipe channels and file descriptor boundaries.
4. **Non-Blocking & Timeout Semantics**: Validates zero-timeout polling with ``struct timeval`` structures and immediate non-blocking returns.

2. Test Battery Matrix
======================

.. list-table::
   :header-rows: 1
   :widths: 10 44 118

   * - Test Suite
     - Target Subsystem
     - Assertions
   * - **Test 1**
     - Pipe Readiness Transitions
     - Verifies writable readiness on write end and non-readable status on empty read end, followed by readability upon write
   * - **Test 2**
     - Unopened Descriptor Error (``EBADF``)
     - Asserts that unopened descriptors in ``fd_set`` return ``-1`` with ``errno == EBADF`` without kernel faults
   * - **Test 3**
     - Microsecond Timeout Expiration
     - Asserts that a 5 millisecond ``select()`` on an idle pipe reader returns ``0`` with cleared bitmasks
   * - **Test 4**
     - Null Bitmask Sleep
     - Verifies high-resolution sleep via ``select(0, NULL, NULL, NULL, &tv)`` with a 2 millisecond timeout
   * - **Test 5**
     - Closed Pipe Handoff (``EOF``)
     - Verifies that closing a pipe write end correctly flags readability to allow readers to detect EOF

3. Usage Examples
=================

Executing Full Select Test Battery
----------------------------------

.. code-block:: bash

   keira:/# test_select
   ==================================================
   Keira Kernel POSIX select() Subsystem Verification
   ==================================================
   [TEST 1] Select readiness transitions on anonymous pipe...
     [OK] Pipe readiness transitions verified
   [TEST 2] EBADF error on unopened descriptor...
     [OK] Unopened descriptor EBADF rejection verified
   [TEST 3] Microsecond timeout expiration on idle descriptor...
     [OK] Timeout expiration verified
   [TEST 4] High-resolution sleep via select(0, NULL, NULL, NULL, &tv)...
     [OK] Null bitmask sleep verified
   [TEST 5] Pipe EOF hangup detection on writer close...
     [OK] Pipe EOF hangup verified
   ==================================================
   [DONE] All POSIX select test cases PASSED.
   ==================================================

Executing Via Canonical Symlink
-------------------------------

.. code-block:: bash

   keira:/# test_select

4. Technical Specifications
===========================

- **Source Path**: ``userland/tests/test_select.c``
- **Binary Location**: ``/bin/test_select``
- **Privilege Level**: Ring 3 unprivileged
- **Dependencies**: Freestanding ``libc.a`` (``<sys/select.h>``, ``<unistd.h>``, ``<stdio.h>``, ``<stdlib.h>``, ``<string.h>``, ``<errno.h>``)
- **System Calls**: ``sys_select`` (Vector 107), ``sys_pipe``, ``sys_read``, ``sys_write``, ``sys_close`` and ``sys_exit``
