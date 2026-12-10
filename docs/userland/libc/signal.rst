.. SPDX-License-Identifier: GPL-2.0-only

POSIX Signal Management Interface
=================================

Signal Control Functions
------------------------

The signal interface in ``userland/libc/src/signal/`` coordinates software interrupt handlers and signal masks:

* ``signal(signum, handler)``: Registers a signal disposition for asynchronous signals (such as ``SIGINT`` or ``SIGTERM``) in the userspace signal handler table.
* ``sigaction(signum, act, oldact)``: Inspects and configures signal handling options, flags and mask sets via ``SYS_SIGACTION`` (Syscall 64).
* ``kill(pid, sig)``: Transmits signals to target processes or process groups via ``sys_kill`` (Syscall 22).
* ``raise(sig)``: Invokes the registered userspace handler for ``sig`` in the calling process.
