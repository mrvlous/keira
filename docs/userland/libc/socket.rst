.. SPDX-License-Identifier: GPL-2.0-only

BSD Sockets Network & IPC Interface
===================================

Socket Management Architecture
------------------------------

The BSD socket implementation in ``userland/libc/src/socket/`` provides POSIX-compliant transport communication abstractions across local IPC endpoints and IPv4 network stacks (``userland/libc/include/sys/socket.h``):

Supported Domains & Socket Types
--------------------------------

* **Address Families**:
  * ``AF_INET``: Internet Protocol version 4 (IPv4) addressing with 32-bit addresses and 16-bit port numbers.
  * ``AF_UNIX`` (``AF_LOCAL``): Local Unix domain stream and datagram sockets communicating through VFS filesystem paths.
* **Socket Types**:
  * ``SOCK_STREAM``: Sequenced, reliable, two-way connection-oriented byte streams (TCP or Unix stream sockets).
  * ``SOCK_DGRAM``: Connectionless, unreliable datagram messages of fixed maximum length (UDP or Unix datagram sockets).
  * ``SOCK_RAW``: Raw network layer packets bypassing transport processing (ICMP, raw IP).

Core Socket Functions
---------------------

* ``socket(domain, type, protocol)``: Allocates an endpoint file descriptor via ``sys_socket`` (Syscall 24).
* ``socketpair(domain, type, protocol, sv)``: Creates a pair of connected anonymous sockets via ``sys_socketpair`` (Syscall 105).
* ``connect(sockfd, addr, addrlen)``: Initiates a connection to a remote socket address via ``sys_connect`` (Syscall 25).
* ``listen(sockfd, backlog)``: Marks a connection-oriented socket as passive, accepting incoming connections up to the specified backlog via ``SYS_LISTEN`` (Syscall 26).
* ``accept(sockfd, addr, addrlen)``: Extracts the first connection request on the queue, creating a new connected socket descriptor via ``SYS_ACCEPT`` (Syscall 27).
* ``send(sockfd, buf, len, flags)``: Transmits payload bytes over a connected socket descriptor via ``write()`` / ``sys_write`` (Syscall 8).
* ``recv(sockfd, buf, len, flags)``: Receives inbound payload bytes from a connected socket descriptor via ``read()`` / ``sys_read`` (Syscall 7).
* ``sys_tls_attach(sockfd, hostname, flags)``: Upgrades a connected TCP socket to an RFC 8446 TLS 1.3 session via ``SYS_TLS_CONNECT`` (Syscall 33).
