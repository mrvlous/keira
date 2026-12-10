.. SPDX-License-Identifier: GPL-2.0-only

POSIX Signal Delivery & Interruption Architecture
=================================================

Signal Subsystem Overview
-------------------------

Keira provides standard POSIX signal management in ``crates/task/src/signal/`` (``posix.rs``, ``dispatch.rs``, ``action.rs`` and ``job.rs``) and scheduler delivery in ``crates/task/src/scheduler/signal.rs``, delivering asynchronous hardware fault traps, software interrupts and terminal control signals to tasks.

Standard Signals & Default Dispositions
---------------------------------------

.. list-table::
   :header-rows: 1
   :widths: 15 15 70

   * - Signal
     - Number
     - Default Action & Trigger Conditions
   * - ``SIGHUP``
     - 1
     - Terminate; controlling terminal hang up.
   * - ``SIGINT``
     - 2
     - Terminate; terminal interrupt character (Ctrl+C).
   * - ``SIGQUIT``
     - 3
     - Core dump; terminal quit character (Ctrl+\\).
   * - ``SIGILL``
     - 4
     - Core dump; illegal instruction CPU hardware fault (``#UD``).
   * - ``SIGFPE``
     - 8
     - Core dump; division by zero CPU hardware fault (``#DE``).
   * - ``SIGKILL``
     - 9
     - Uncatchable process termination.
   * - ``SIGSEGV``
     - 11
     - Core dump; unhandled memory dereference or W^X violation (``#PF``).
   * - ``SIGPIPE``
     - 13
     - Terminate; write to pipe or socket with no active readers.
   * - ``SIGCHLD``
     - 17
     - Ignored; child process terminated or stopped.

Pending Signal Delivery Window
------------------------------

Pending signals are tracked via a 32-bit bitmask per task. When a task transitions from kernel mode back to user mode (upon returning from an interrupt handler or system call), the kernel evaluates the pending signal mask and executes the registered disposition before restoring userland CPU registers.
