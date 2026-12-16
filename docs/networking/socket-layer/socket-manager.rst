.. SPDX-License-Identifier: GPL-2.0-only

Kernel Socket Table & Port Registry
===================================

Registry Architecture
---------------------

The global ``SOCKET_TABLE`` in ``crates/net/src/socket/table.rs`` maintains active ``SocketEntry`` instances across all processes:

* **Capacity**: Up to 32 active socket instances concurrently (``MAX_SOCKETS = 32``), each with a 16384-byte receive buffer (``SOCKET_BUF_SIZE``) and a 4096-byte transmit buffer (``SOCKET_TX_BUF_SIZE``).
* **Identifier Allocation**: Monotonic non-zero ``u32`` socket IDs assigned via ``NEXT_SOCKET_ID``.

Socket System Call Dispatch
---------------------------

The socket manager coordinates POSIX socket operations:

* ``sys_socket`` (Syscall 24): Allocates an unused slot in ``SOCKET_TABLE`` and installs a corresponding file descriptor.
* ``sys_connect`` (Syscall 25): Initiates a three-way TCP handshake or associates destination addresses for UDP/UNIX sockets.
* ``sys_listen`` (Syscall 26): Validates an open socket descriptor and returns ``-ENOSYS`` (passive server accept loops are unimplemented).
* ``sys_accept`` (Syscall 27): Validates an open socket descriptor and returns ``-ENOSYS``.
* ``sys_socketpair`` (Syscall 105): Allocates two interconnected ``AF_UNIX`` socket descriptors via ``create_socketpair``.
