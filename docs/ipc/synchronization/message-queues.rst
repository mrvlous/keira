.. SPDX-License-Identifier: GPL-2.0-only

POSIX Message Queues (mqueue)
=============================

Subsystem Overview
------------------

POSIX message queues in Keira (implemented in ``crates/ipc/src/mqueue``) provide priority-ordered inter-process message passing with kernel-enforced capacity limits.

System Call Vectors
-------------------

The message queue subsystem is exposed through five system calls:

* ``sys_mq_open`` (Syscall 84): Opens or creates a named message queue with specified mode, permissions and queue attributes.
* ``sys_mq_unlink`` (Syscall 85): Removes a named message queue from the global kernel registry.
* ``sys_mq_timedsend`` (Syscall 86): Enqueues a message into the queue according to its integer priority.
* ``sys_mq_timedreceive`` (Syscall 87): Dequeues the highest-priority oldest message from the queue.
* ``sys_mq_getsetattr`` (Syscall 88): Queries or modifies blocking flags and queue capacity limits.

Priority Ordering & Queue Limits
--------------------------------

Messages are ordered strictly by priority (highest integer value dequeued first). Messages possessing equal priority are dispatched in FIFO order. Default queue limits enforce a maximum of 10 messages per queue and 512 bytes per individual message payload, ensuring bounded kernel memory consumption.
