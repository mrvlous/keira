.. SPDX-License-Identifier: GPL-2.0-only

Zero-Copy Splice & Anonymous Pipe Channels
==========================================

Subsystem Architecture
----------------------

Anonymous pipes in Keira (implemented in ``crates/ipc/src/pipe``) provide unidirectional stream communication between related processes. Up to 32 concurrent ``PipeChannel`` instances (``MAX_PIPES``) are backed by 4096-byte circular kernel ring buffers (``PIPE_BUFFER_CAPACITY``).

Descriptor Pairs & Directionality
---------------------------------

Invoking ``sys_pipe`` (Syscall 23) or ``sys_pipe2`` (Syscall 96) allocates two distinct file descriptors in the calling task's descriptor table:

* **Read Descriptor (``pipefd[0]``)**: Configured with ``is_pipe = true`` and ``pipe_write = false``.
* **Write Descriptor (``pipefd[1]``)**: Configured with ``is_pipe = true`` and ``pipe_write = true``.

Both descriptors reference a common shared ``PipeChannel`` instance identified by a unique 32-bit ``pipe_id``.

Zero-Copy Splice Engine
-----------------------

The ``sys_splice`` (Syscall 47) and ``sys_vmsplice`` (Syscall 48) vectors route data between file descriptors and pipe buffers without copying payload bytes into user-space intermediate memory:

1. **Bounded Splice Transfers**: ``sys_splice`` enforces a maximum transfer length of 256 MiB (``0x1000_0000`` bytes) per invocation; ``sys_vmsplice`` supports up to 1024 scatter-gather I/O segments (``nr_segs``) of 4096 bytes each.
2. **Scatter-Gather Transfers**: Feeds network socket transmit queues directly from disk blocks, maximizing throughput on high-bandwidth Ethernet interfaces.
3. **Broken Pipe Trapping**: When all read descriptors for a pipe are closed, subsequent writes immediately trigger delivery of ``SIGPIPE`` (Signal 13) to the writing process and return ``-EPIPE``.
