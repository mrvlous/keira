.. SPDX-License-Identifier: GPL-2.0-only

Freestanding C Library io_uring Interface
=========================================

Overview
--------

Keira provides a freestanding userspace implementation of the ``liburing`` interface in ``userland/libc/src/uring/``, allowing Ring 3 C programs to interact with the kernel's asynchronous I/O engine without external dependencies.

Core Library API Functions
--------------------------

Initialization & Teardown
~~~~~~~~~~~~~~~~~~~~~~~~~

.. code-block:: c

   int io_uring_queue_init(uint32_t entries, struct io_uring *ring, uint32_t flags);
   void io_uring_queue_exit(struct io_uring *ring);

* ``io_uring_queue_init()``: Invokes ``sys_io_uring_setup`` (Syscall 80) to allocate kernel ring instances and binds the userspace pointers to the mapped SQ and CQ memory pages.
* ``io_uring_queue_exit()``: Closes the ring file descriptor via ``sys_close`` (Syscall 6), signaling the kernel to clean up virtual memory mappings and reclaim physical frames.

Submission Queue Management
~~~~~~~~~~~~~~~~~~~~~~~~~~~

.. code-block:: c

   struct io_uring_sqe *io_uring_get_sqe(struct io_uring *ring);
   int io_uring_submit(struct io_uring *ring);

* ``io_uring_get_sqe()``: Returns a pointer to the next available SQE in the submission ring, automatically zeroing its payload and incrementing the internal tail pointer.
* ``io_uring_submit()``: Calculates pending submission count and triggers kernel processing via ``sys_io_uring_enter`` (Syscall 81).

Completion Queue Harvesting
~~~~~~~~~~~~~~~~~~~~~~~~~~~

.. code-block:: c

   int io_uring_peek_cqe(struct io_uring *ring, struct io_uring_cqe **cqe_ptr);
   void io_uring_cqe_seen(struct io_uring *ring, struct io_uring_cqe *cqe);

* ``io_uring_peek_cqe()``: Inspects the completion queue for finished events without blocking, returning the address of the pending CQE.
* ``io_uring_cqe_seen()``: Advances the userland CQ head pointer, acknowledging event consumption.
