.. SPDX-License-Identifier: GPL-2.0-only

POSIX I/O Architecture & Stream Semantics
=========================================

Stream Abstraction Architecture
-------------------------------

Keira provides a unified stream abstraction connecting userland processes to regular files, character devices, block devices, dynamic pseudo-files and inter-process pipes:

File Descriptor Tables & Allocation
-----------------------------------

Each process maintains an isolated array of open file descriptor references:

* Index 0: ``stdin`` (Standard Input, default connected to ``/dev/tty0`` or pipe read end)
* Index 1: ``stdout`` (Standard Output, default connected to active console or terminal)
* Index 2: ``stderr`` (Standard Error, unbuffered diagnostic output)

File table slots are dynamically assigned via the lowest available integer index strategy complying with POSIX specifications.

File Status Flags & Control Operations
--------------------------------------

* ``O_RDONLY``, ``O_WRONLY``, ``O_RDWR``: Open access modes enforced by the VFS.
* ``O_NONBLOCK``: Non-blocking mode where ``read`` and ``write`` return ``EAGAIN`` or ``EWOULDBLOCK`` instead of suspending the task when data is unavailable.
* ``O_APPEND``: File write operations automatically seek to the current file end before appending data.
* ``O_CLOEXEC``: File descriptors flagged with close-on-exec are automatically closed upon successful ``execve`` system calls.
* Descriptor flags and status are configured at runtime via ``fcntl(fd, cmd, arg)`` (Syscall 72).
