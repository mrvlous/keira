.. SPDX-License-Identifier: GPL-2.0-only

POSIX System Services Wrapper (unistd)
======================================

Subsystem Overview
------------------

The ``unistd`` library in ``userland/libc/src/unistd/`` wraps fundamental POSIX system call vectors into ergonomic, standard C interfaces (``userland/libc/include/unistd.h``):

File Descriptor I/O Primitives
------------------------------

* ``read(fd, buf, count)``: Reads up to ``count`` bytes from an open file descriptor into a user buffer via ``sys_read`` (Syscall 7).
* ``write(fd, buf, count)``: Transmits up to ``count`` bytes from a user buffer to an open file descriptor via ``sys_write`` (Syscall 8).
* ``close(fd)``: Deallocates the file descriptor index and decrements the underlying file table reference count via ``sys_close`` (Syscall 9).
* ``lseek(fd, offset, whence)``: Repositions the read/write byte offset within an open regular file or block device via ``sys_lseek`` (Syscall 10), supporting ``SEEK_SET``, ``SEEK_CUR`` and ``SEEK_END``.
* ``dup(oldfd)`` / ``dup2(oldfd, newfd)``: Duplicates an open file descriptor onto the lowest unused descriptor or a specific target index via ``sys_dup`` (Syscall 84) or ``sys_dup2`` (Syscall 85).
* ``link(oldpath, newpath)``: Creates a hard link to an existing EXT4 inode via ``sys_link`` (Syscall 115) so both directory entries share data extents and link count.
* ``pipe(pipefd)``: Creates a unidirectional data channel returning two file descriptors (read end in ``pipefd[0]``, write end in ``pipefd[1]``) via ``SYS_PIPE`` (Syscall 23).

Process Lifecycle & Environment Management
------------------------------------------

* ``fork()``: Clones the calling process to create an exact child process with isolated Copy-on-Write address space via ``sys_fork`` (Syscall 30).
* ``execve(pathname, argv, envp)``: Replaces the current process virtual memory, stack and execution registers with an ELF executable via ``SYS_EXEC`` (Syscall 5).
* ``getpid()`` / ``getppid()``: Retrieves the process ID and parent process ID of the calling process via ``sys_getpid`` (Syscall 14) and ``sys_getppid`` (Syscall 63).
* ``getuid()`` / ``geteuid()`` / ``getgid()`` / ``getegid()``: Queries real and effective user and group identities via dedicated credential system calls.
* ``chdir(path)`` / ``getcwd(buf, size)``: Inspects and updates the current working directory of the process via ``sys_chdir`` (Syscall 16) and ``sys_getcwd`` (Syscall 15).
* ``sleep(seconds)``: Suspends the calling task for a duration of whole seconds using ``nanosleep``.
