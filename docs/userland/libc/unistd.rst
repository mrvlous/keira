.. SPDX-License-Identifier: GPL-2.0-only

POSIX System Services Wrapper (unistd)
======================================

Subsystem Overview
------------------

The ``unistd`` library in ``userland/libc/src/unistd/`` wraps fundamental POSIX system call vectors into ergonomic, standard C interfaces (``userland/libc/include/unistd.h``):

File Descriptor I/O Primitives
------------------------------

* ``read(fd, buf, count)``: Reads up to ``count`` bytes from an open file descriptor into a user buffer via ``sys_read`` (Syscall 3).
* ``write(fd, buf, count)``: Transmits up to ``count`` bytes from a user buffer to an open file descriptor via ``sys_write`` (Syscall 4).
* ``close(fd)``: Deallocates the file descriptor index and decrements the underlying file table reference count via ``sys_close`` (Syscall 6).
* ``lseek(fd, offset, whence)``: Repositions the read/write byte offset within an open regular file or block device via ``sys_lseek`` (Syscall 19), supporting ``SEEK_SET``, ``SEEK_CUR`` and ``SEEK_END``.
* ``dup(oldfd)`` / ``dup2(oldfd, newfd)``: Duplicates an open file descriptor onto the lowest unused descriptor or a specific target index via ``sys_dup`` (Syscall 41) or ``sys_dup2`` (Syscall 63).
* ``pipe(pipefd)``: Creates a unidirectional data channel returning two file descriptors (read end in ``pipefd[0]``, write end in ``pipefd[1]``) via ``sys_pipe`` (Syscall 42).

Process Lifecycle & Environment Management
------------------------------------------

* ``fork()``: Clones the calling process to create an exact child process with isolated Copy-on-Write address space via ``sys_fork`` (Syscall 2).
* ``execve(pathname, argv, envp)``: Replaces the current process virtual memory, stack and execution registers with an ELF executable via ``sys_execve`` (Syscall 11).
* ``getpid()`` / ``getppid()``: Retrieves the process ID and parent process ID of the calling process via ``sys_getpid`` (Syscall 20) and ``sys_getppid`` (Syscall 64).
* ``getuid()`` / ``geteuid()`` / ``getgid()`` / ``getegid()``: Queries real and effective user and group identities via dedicated credential system calls.
* ``chdir(path)`` / ``getcwd(buf, size)``: Inspects and updates the current working directory of the process via ``sys_chdir`` (Syscall 12) and ``sys_getcwd`` (Syscall 79).
* ``sleep(seconds)``: Suspends the calling task for a duration of whole seconds using ``nanosleep``.
