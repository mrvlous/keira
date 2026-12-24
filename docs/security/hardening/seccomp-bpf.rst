.. SPDX-License-Identifier: GPL-2.0-only

Secure Computing Mode with BPF (seccomp)
========================================

Sandboxing Architecture
-----------------------

The seccomp subsystem in ``crates/task/src/security/seccomp.rs`` provides per-task system call sandboxing for untrusted userland processes. Every ``Task`` carries its own ``SeccompState``, so filtering one process never changes the policy of another process or of the Ring 0 supervisor. Processes can voluntarily restrict their available system call surface via ``SYS_SECCOMP`` (Vector 52).

Operational Filter Modes
------------------------

The dispatcher evaluates the calling task's seccomp state before every system call, including ``SYS_SECCOMP`` itself:

* ``SeccompMode::Disabled``: Permits all system calls to execute normally.
* ``SeccompMode::Strict`` (``SECCOMP_SET_MODE_STRICT = 0``): Permits only essential I/O, exit, sigreturn and seccomp vectors (``1``, ``2``, ``7``, ``8``, ``15``, ``16``, ``52`` and ``65``), blocking all other system calls. Calling ``SYS_SECCOMP`` in strict mode is idempotent for ``SECCOMP_SET_MODE_STRICT`` and returns ``-EPERM`` when it attempts to switch modes.
* ``SeccompMode::Filter`` (``SECCOMP_SET_MODE_FILTER = 1``): Evaluates the system call number against the task's 128-bit ``allowed_mask: [u64; 2]`` bitmask, recording violations and the offending vector in ``total_violations`` and ``last_violation_syscall``.

Monotonic Transitions and Inheritance
-------------------------------------

Once seccomp filtering is activated on a process via ``SYS_SECCOMP``, the restriction cannot be revoked or loosened. Only a task in ``Disabled`` mode can activate ``Strict`` or ``Filter`` mode; switching to ``Disabled``, changing between active modes or attempting to switch from ``Filter`` to ``Strict`` fails. Active filter masks cannot be expanded with ``allow_syscall()``; only additional denials are accepted. Unsupported operations or non-zero flags return ``-EINVAL`` and attempts to relax an active sandbox return ``-EPERM``.

The complete task seccomp state, including mode, mask and telemetry counters, is copied by ``fork()``, ``clone()`` and ``spawn_user()``. Child processes therefore inherit the parent sandbox state and remain isolated from unrelated tasks. Executing a new Ring 3 program through the supervisor snapshots and restores the supervisor's own seccomp state rather than mutating global sandbox fields.
