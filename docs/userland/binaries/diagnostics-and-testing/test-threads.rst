.. SPDX-License-Identifier: GPL-2.0-only


test_threads Freestanding Multithreading Test Suite
===================================================

The ``/bin/test_threads`` executable is a freestanding Ring 3 test suite validating multithreading and thread synchronization primitives.

The i686 scheduler does not currently support ``clone``. On i686, thread
creation fails and this test cannot pass; the syscall currently reports
``ENOMEM`` for the unsupported operation.

1. Architectural Purpose
========================

Thread verification is exercised in Ring 3 against the work-stealing APIC kernel scheduler:

1. **Thread Spawning**: Tests ``clone`` syscall with ``CLONE_VM`` and ``CLONE_THREAD`` flags.
2. **Mutex Synchronization**: Verifies userland mutex locking, atomic fast paths and futex sleep contention.
3. **Thread Join & Exit**: Ensures thread stacks and descriptors are reclaimed cleanly upon termination.

2. Command-Line Options
=======================

This test does not parse command-line options.

3. Usage Examples
=================

.. code-block:: bash

   # Execute multithreading verification suite:
   keira:/# /bin/test_threads
   Keira Multi-Threading Test Suite
   [TEST] Spawning 4 concurrent POSIX threads...
   ...
   [DONE] Multi-Threading Test Battery Passed.

4. Technical Specifications
===========================

- **Source Path**: ``userland/tests/test_threads.c``
- **Binary Location**: ``/bin/test_threads``
- **Privilege Level**: Ring 3 unprivileged
