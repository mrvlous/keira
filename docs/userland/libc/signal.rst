.. SPDX-License-Identifier: GPL-2.0-only

POSIX Signal Management Interface
=================================

Signal Control Functions
------------------------

The signal interface in ``userland/libc/src/signal/`` coordinates software interrupt handlers and signal masks:

* ``signal(signum, handler)``: Registers a signal disposition for asynchronous signals (such as ``SIGINT`` or ``SIGTERM``) via ``sys_signal`` (Syscall 47).
* ``sigaction(signum, act, oldact)``: Inspects and configures signal handling options, flags and mask sets via ``sys_sigaction`` (Syscall 14).
* ``kill(pid, sig)``: Transmits signals to target processes or process groups via ``sys_kill`` (Syscall 37).
* ``raise(sig)``: Sends a signal directly to the calling thread via ``kill(getpid(), sig)``.
