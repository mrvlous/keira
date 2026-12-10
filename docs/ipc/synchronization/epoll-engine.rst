.. SPDX-License-Identifier: GPL-2.0-only

Epoll Event Multiplexer Engine
==============================

Architecture & Overview
-----------------------

Keira implements the Linux-compatible ``epoll`` I/O event notification facility in ``crates/ipc/src/event/epoll.rs``. It manages up to 16 concurrent ``EpollInstance`` slots (``MAX_EPOLL_INSTANCES``), each monitoring up to 32 file descriptors (``MAX_EPOLL_ITEMS``).

System Call API Vectors
-----------------------

The subsystem provides three system calls:

* ``sys_epoll_create`` (Syscall 55): Creates an ``EpollInstance`` descriptor in ``EPOLL_TABLE`` (assigning ``epfd`` starting at 100) for a positive ``size`` parameter.
* ``sys_epoll_ctl`` (Syscall 56): Adds, modifies or removes monitored file descriptors using ``EPOLL_CTL_ADD`` (1), ``EPOLL_CTL_DEL`` (2) and ``EPOLL_CTL_MOD`` (3).
* ``sys_epoll_wait`` (Syscall 57): Polls registered descriptors and blocks the calling task on a kernel wait queue until registered events fire or the specified timeout expires.

Monitored Event Flags
---------------------

.. list-table::
   :header-rows: 1
   :widths: 25 75

   * - Flag Name
     - Description & Semantics
   * - ``EPOLLIN``
     - Available data ready for non-blocking read on socket, pipe, eventfd or TTY.
   * - ``EPOLLOUT``
     - Buffer capacity available for non-blocking write.
   * - ``EPOLLERR``
     - Error condition detected on the underlying hardware device or stream.
   * - ``EPOLLHUP``
     - Hang up occurred on the remote peer connection or write end of pipe.
   * - ``EPOLLET``
     - Edge-triggered notification mode, delivering events only on state transitions.

Kernel Wait Queue Coordination
------------------------------

When an application calls ``sys_epoll_wait``, the kernel inspects all registered descriptors. If no events are immediately ready, the calling task enters ``TaskState::Blocked`` on the epoll instance wait queue, relinquishing CPU cycles until an interrupt handler or socket packet wakes the queue.
