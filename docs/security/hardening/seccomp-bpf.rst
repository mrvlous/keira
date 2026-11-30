.. SPDX-License-Identifier: GPL-2.0-only

Secure Computing Mode with BPF (seccomp)
========================================

Sandboxing Architecture
-----------------------

The seccomp subsystem in ``crates/security/`` provides system call sandboxing for untrusted userland processes. By attaching BPF filtering programs to task execution contexts, processes can voluntarily restrict their available system call surface.

Operational Filter Actions
--------------------------

When a system call trap occurs, the registered BPF program evaluates the architecture, system call number and arguments, returning an action code:

* ``SECCOMP_RET_ALLOW``: Permits system call dispatch to execute normally.
* ``SECCOMP_RET_ERRNO``: Aborts system call dispatch immediately, returning a simulated POSIX error code (such as ``-EPERM`` or ``-EACCES``) without invoking the kernel handler.
* ``SECCOMP_RET_KILL_PROCESS``: Aborts execution immediately and delivers ``SIGSYS`` to terminate the offending task.

Inheritance Invariants
----------------------

Once seccomp filtering is activated on a process via ``prctl(PR_SET_SECCOMP)``, the restriction cannot be revoked or loosened. All child processes created via ``fork()`` inherit the parent filter chain, ensuring durable isolation across sandboxed worker threads.
