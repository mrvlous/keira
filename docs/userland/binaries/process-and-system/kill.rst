.. SPDX-License-Identifier: GPL-2.0-only

kill Freestanding Core Utility
==============================

The ``kill`` executable (``/bin/kill``) is a freestanding Ring 3 core utility that sends POSIX signals to specified processes.

1. Architectural Purpose
========================

Signal transmission is delegated to userspace, utilizing the standard ``sys_kill(pid, sig)`` system call vector:

1. **POSIX Signal Delivery**: Dispatches signals to target process IDs via vector 22 (``sys_kill``).
2. **Numeric Signal Specification**: Accepts numeric signal arguments (e.g. ``-9``, ``-15``), defaulting to ``SIGTERM`` (15).
3. **Signal Table Listing**: Supports ``-l``/``--list`` to inspect supported signals and their associated numeric values.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 10 16 59

   * - Option
     - Long Option
     - Description
   * - ``-<sig>``
     - *N/A*
     - Sends numeric signal ``<sig>`` (default: 15 for ``SIGTERM``)
   * - ``-l``
     - ``--list``
     - Lists all supported signal names and values
   * - ``-h``
     - ``--help``
     - Displays usage summary and exits with status 0

3. Usage Examples
=================

.. code-block:: bash

   # Terminate process 42 gracefully (SIGTERM 15):
   keira:/# kill 42

   # Force kill process 42 (SIGKILL 9):
   keira:/# kill -9 42

   # List all available signals:
   keira:/# kill -l
    1) SIGHUP       2) SIGINT       3) SIGQUIT      6) SIGABRT
    9) SIGKILL     11) SIGSEGV     13) SIGPIPE     14) SIGALRM
   15) SIGTERM     17) SIGCHLD     18) SIGCONT     19) SIGSTOP

4. Technical Specifications
===========================

- **Source Path**: ``userland/procutils/kill.c``
- **Binary Location**: ``/bin/kill``
- **Privilege Level**: Ring 3 unprivileged
- **System Call**: ``sys_kill`` (vector 22)
