.. SPDX-License-Identifier: GPL-2.0-only

Kernel Socket Table & Port Registry
===================================

Registry Architecture
---------------------

The global socket table in ``crates/net/src/socket/table.rs`` maintains active socket instances across all processes:

* **Capacity**: Up to 64 active socket instances concurrently.
* **Synchronization**: Protected by a global ticket spinlock for thread-safe binding, connection state transitions and descriptor lookups.

Socket System Call Dispatch
---------------------------

The socket manager coordinates POSIX socket operations:

* ``sys_socket`` (Syscall 48): Allocates an unused slot in the global table and installs a corresponding file descriptor.
* ``sys_bind`` (Syscall 49): Validates and associates a local IPv4 port or UNIX filesystem path with the socket handle.
* ``sys_connect`` (Syscall 50): Initiates a three-way TCP handshake or associates destination addresses for UDP datagrams.
* ``sys_listen`` (Syscall 51): Configures incoming connection backlog queues for TCP servers.
* ``sys_accept`` (Syscall 52): Dequeues established connections, returning newly provisioned socket file descriptors.
