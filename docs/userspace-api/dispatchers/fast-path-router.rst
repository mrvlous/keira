.. SPDX-License-Identifier: GPL-2.0-only

System Call Fast-Path Dispatcher & Router
=========================================

Dispatcher Architecture
-----------------------

The system call dispatcher in ``crates/syscall/src/dispatcher/mod.rs`` routes incoming system calls from assembly traps directly to typed Rust handler functions:

1. **Vector Range Verification**: Verifies that the requested system call ID resides within the valid registered vector range (Syscalls 1 through 114 plus Linux-compat aliases ``160``, ``169``, ``302``, ``318`` and ``360``). Unassigned or out-of-bounds syscall numbers return ``-ENOSYS`` immediately.
2. **Argument Marshalling**: Casts raw 64-bit CPU registers into appropriate integer widths, path slices and memory pointers, executing sign-extension normalization for 32-bit parameters on ``i686``.
3. **Privilege & Capability Checks**: Restricts administrative calls (such as ``init_module``, ``delete_module``, ``syslog``, ``ptrace`` and hardware mitigation modifications) strictly to callers with ``euid == 0``, rejecting unprivileged execution with ``-EPERM``.
