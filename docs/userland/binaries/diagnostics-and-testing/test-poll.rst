.. SPDX-License-Identifier: GPL-2.0-only

test_poll Freestanding Core Utility
===================================

The ``test_poll`` executable (``/bin/test_poll``) is a freestanding Ring 3 test utility validating the POSIX ``poll`` synchronous I/O multiplexing subsystem and Century-Plus Syscall 106 (``SYS_POLL``).

1. Architectural Purpose
========================

In accordance with UNIX purity in Keira ``v0.11.0`` (introduced in ``v0.8.0``), synchronous multiplexing verification is implemented as a freestanding unprivileged Ring 3 binary:

1. **Ring 3 Privilege Isolation**: Executes entirely in unprivileged Ring 3, invoking Syscall 106 (``SYS_POLL``) through the libc wrapper ``poll()``.
2. **Readiness State Machine Verification**: Tests edge-triggered and level-triggered transitions across ``POLLIN``, ``POLLOUT``, ``POLLHUP`` and ``POLLNVAL``.
3. **Multi-Descriptor Scalability**: Validates simultaneous polling across multiple pipe endpoints and character device descriptors.
4. **Non-Blocking & Timeout Semantics**: Validates zero-timeout non-blocking poll cycles and immediate readiness reporting.

2. Test Battery Matrix
======================

.. list-table::
   :header-rows: 1
   :widths: 10 38 117

   * - Test Suite
     - Target Subsystem
     - Assertions
   * - **Test 1**
     - Pipe Readiness Transitions
     - Verifies ``POLLOUT`` on write end and lack of ``POLLIN`` on empty read end, followed by active ``POLLIN`` upon transmission
   * - **Test 2**
     - Negative & Invalid Descriptors
     - Verifies that negative descriptors (``-1``) are ignored and unopened descriptors report ``POLLNVAL`` without kernel faults
   * - **Test 3**
     - Timeout Expiration
     - Asserts that a 5 millisecond poll on an empty pipe reader returns ``0`` with zero ``revents``
   * - **Test 4**
     - Closed Pipe Handoff (``POLLHUP``)
     - Verifies that closing a pipe write end correctly triggers ``POLLHUP`` on the reader

3. Usage Examples
=================

Executing Full Poll Test Battery
--------------------------------

.. code-block:: bash

   keira:/# test_poll
   ==================================================
   Keira Kernel POSIX I/O Multiplexing Verification
   ==================================================
   [TEST 1] Poll readiness transitions on anonymous pipe...
     [OK] Pipe readiness transitions verified
   [TEST 2] Negative and unopened descriptor handling...
     [OK] Negative descriptor ignoring and POLLNVAL verified
   [TEST 3] Millisecond timeout expiration on idle descriptor...
     [OK] Timeout expiration verified
   [TEST 4] Peer disconnect and POLLHUP propagation...
     [OK] POLLHUP detection verified
   ==================================================
   [DONE] All POSIX poll test cases PASSED.
   ==================================================

Executing Via Canonical Symlink
-------------------------------

.. code-block:: bash

   keira:/# test_poll

4. Technical Specifications
===========================

- **Source Path**: ``userland/tests/test_poll.c``
- **Binary Location**: ``/bin/test_poll``
- **Privilege Level**: Ring 3 unprivileged
- **Dependencies**: Freestanding ``libc.a`` (``<poll.h>``, ``<unistd.h>``, ``<stdio.h>``, ``<stdlib.h>``, ``<string.h>``, ``<errno.h>``)
- **System Calls**: ``sys_poll`` (Vector 106), ``sys_pipe``, ``sys_read``, ``sys_write``, ``sys_close`` and ``sys_exit``
