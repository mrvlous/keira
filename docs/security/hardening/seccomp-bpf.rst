.. SPDX-License-Identifier: GPL-2.0-only

Secure Computing Mode with BPF (seccomp)
========================================

Sandboxing Architecture
-----------------------

The seccomp subsystem in ``crates/task/src/security/seccomp.rs`` provides system call sandboxing for untrusted userland processes. Processes can voluntarily restrict their available system call surface via ``SYS_SECCOMP`` (Vector 52).

Operational Filter Modes
------------------------

When a system call trap occurs, ``check_syscall()`` evaluates the active ``SeccompMode`` in ``SECCOMP_STATE``:

* ``SeccompMode::Disabled``: Permits all system calls to execute normally.
* ``SeccompMode::Strict`` (``SECCOMP_SET_MODE_STRICT = 0``): Permits only essential I/O, exit, sigreturn and seccomp vectors (``1``, ``2``, ``7``, ``8``, ``15``, ``16``, ``52`` and ``65``), blocking all other system calls.
* ``SeccompMode::Filter`` (``SECCOMP_SET_MODE_FILTER = 1``): Evaluates the system call number against a 128-bit ``allowed_mask: [u64; 2]`` bitmask, recording violations and the offending vector in ``total_violations`` and ``last_violation_syscall``.

Inheritance Invariants
----------------------

Once seccomp filtering is activated on a process via ``SYS_SECCOMP``, the restriction cannot be revoked or loosened. All child processes created via ``fork()`` inherit the parent sandbox state, ensuring durable isolation across worker processes.
