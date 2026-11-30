.. SPDX-License-Identifier: GPL-2.0-only

Zero-Copy Splice & Anonymous Pipe Channels
==========================================

Subsystem Architecture
----------------------

Anonymous pipes in Keira (implemented in ``crates/ipc/src/pipe``) provide unidirectional stream communication between related processes. Pipes are backed by 4096-byte circular kernel ring buffers protected by ticket spinlocks.

Descriptor Pairs & Directionality
---------------------------------

Invoking ``sys_pipe`` (Syscall 42) allocates two distinct file descriptors in the calling task's descriptor table:

* **Read Descriptor (``pipefd[0]``)**: Configured with ``is_pipe = true`` and ``pipe_write = false``.
* **Write Descriptor (``pipefd[1]``)**: Configured with ``is_pipe = true`` and ``pipe_write = true``.

Both descriptors reference a common shared pipe channel instance identified by a unique 32-bit ``pipe_id``.

Zero-Copy Splice Engine
-----------------------

The ``sys_splice`` (Syscall 70) vector routes data between arbitrary file descriptors and pipe buffers without copying payload bytes into user-space intermediate memory:

1. **Page Re-mapping**: Re-maps backing page frames directly from the filesystem page cache into the pipe buffer descriptor table.
2. **Scatter-Gather Transfers**: Feeds network socket transmit queues directly from disk blocks, maximizing throughput on high-bandwidth Ethernet interfaces.
3. **Broken Pipe Trapping**: When all read descriptors for a pipe are closed, subsequent writes immediately trigger delivery of ``SIGPIPE`` (Signal 13) to the writing process and return ``-EPIPE``.
