.. SPDX-License-Identifier: GPL-2.0-only

Fault Containment & Core Dump Generation
========================================

Hardware Exception Containment
------------------------------

When an unprivileged Ring 3 process encounters an unhandled CPU hardware exception, the kernel traps and isolates the fault without compromising supervisor stability or interrupting unrelated tasks:

* **Division by Zero (``#DE`` - Vector 0)**: Trapped and converted into ``SIGFPE`` (Signal 8).
* **Invalid Opcode (``#UD`` - Vector 6)**: Trapped and converted into ``SIGILL`` (Signal 4).
* **Page Fault (``#PF`` - Vector 14)**: Unmapped memory accesses, non-present page touches and hardware W^X violations are converted into ``SIGSEGV`` (Signal 11).

Core Dump Generation
--------------------

If the offending process does not have a registered userland signal handler, the kernel terminates the task and serializes a diagnostic core dump:

1. **Target Artifact**: Written to ``/var/log/core_<pid>.dmp`` on persistent storage or root filesystem.
2. **Recorded Telemetry**: Captures complete CPU register state (general registers, instruction pointer, stack pointer, CPU flags), process credentials and active VMA memory mappings to assist offline debugging.
