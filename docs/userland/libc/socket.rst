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

* ``socket(domain, type, protocol)``: Allocates an endpoint file descriptor via ``sys_socket`` (Syscall 80).
* ``bind(sockfd, addr, addrlen)``: Binds a local protocol address or filesystem path to the socket descriptor via ``sys_bind`` (Syscall 81).
* ``connect(sockfd, addr, addrlen)``: Initiates a connection to a remote socket address via ``sys_connect`` (Syscall 82).
* ``listen(sockfd, backlog)``: Marks a connection-oriented socket as passive, accepting incoming connections up to the specified backlog via ``sys_listen`` (Syscall 83).
* ``accept(sockfd, addr, addrlen)``: Extracts the first connection request on the queue, creating a new connected socket descriptor via ``sys_accept`` (Syscall 84).
* ``send(sockfd, buf, len, flags)`` / ``sendto()``: Transmits payload bytes over connected or unconnected datagram channels via ``sys_sendto`` (Syscall 85).
* ``recv(sockfd, buf, len, flags)`` / ``recvfrom()``: Receives inbound packet data via ``sys_recvfrom`` (Syscall 86).
* ``shutdown(sockfd, how)``: Shuts down all or part of a full-duplex connection (``SHUT_RD``, ``SHUT_WR``, ``SHUT_RDWR``) via ``sys_shutdown`` (Syscall 87).
