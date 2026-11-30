.. SPDX-License-Identifier: GPL-2.0-only

BSD Socket Descriptors & Lifecycle Management
=============================================

Socket Abstraction & Descriptors
--------------------------------

BSD sockets in Keira (implemented in ``crates/net/src/socket/handle.rs``) expose uniform stream and datagram I/O through standard POSIX file descriptors.

Supported Address Domains & Types
---------------------------------

* **AF_INET (IPv4)**: Network internet communication using TCP (``SOCK_STREAM``) or UDP (``SOCK_DGRAM``).
* **AF_UNIX (Local IPC)**: Inter-process stream communication over filesystem paths.

Socket Reference Counting & Teardown
------------------------------------

To safely support descriptor duplication (``sys_dup``, ``sys_dup2``, ``sys_fcntl(F_DUPFD)``) and process branching (``sys_fork``), every socket handle maintains an atomic reference counter:

1. **Duplication Increment**: When a socket descriptor is duplicated, ``dup_socket()`` increments the underlying socket's reference count.
2. **Close Decrement**: When ``sys_close`` executes, ``close_socket()`` decrements the reference count.
3. **Resource Reclamation**: Only when the reference counter drops to zero does the socket manager release associated network buffers, teardown TCP control blocks and unbind local port allocations.
