.. SPDX-License-Identifier: GPL-2.0-only

POSIX Message Queues (mqueue)
=============================

Subsystem Overview
------------------

POSIX message queues in Keira (implemented in ``crates/ipc/src/mqueue``) provide priority-ordered inter-process message passing with kernel-enforced capacity limits across up to 8 ``PosixMessageQueue`` slots (``MAX_MQUEUES``) in ``MQUEUE_TABLE``.

System Call Vectors
-------------------

The message queue subsystem is exposed through ``sys_mq_open`` (Syscall 58), backed by the kernel queue operations in ``crates/ipc/src/mqueue/manager.rs``:

* ``mq_open``: Opens or creates a named message queue (1-31 characters) with specified flags, ``max_msg`` and ``msg_size``.
* ``mq_send``: Enqueues a message payload into the queue according to its integer priority.
* ``mq_receive``: Dequeues the highest-priority oldest message from the queue.
* ``mq_unlink``: Removes a named message queue from ``MQUEUE_TABLE``.

Priority Ordering & Queue Limits
--------------------------------

Messages are ordered strictly by priority (highest integer value dequeued first). Messages possessing equal priority are dispatched in FIFO order. Default queue limits enforce a maximum of 16 messages per queue (``MQUEUE_MAX_MSGS``) and 128 bytes per individual message payload (``MQUEUE_MSG_SIZE``), ensuring bounded kernel memory consumption.
