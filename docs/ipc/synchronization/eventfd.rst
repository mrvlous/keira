.. SPDX-License-Identifier: GPL-2.0-only

Event Notification Descriptors (eventfd)
========================================

Overview
--------

The ``eventfd`` mechanism (implemented in ``crates/ipc/src/event/eventfd.rs``) provides inter-process and kernel-to-userland event notification via an unsigned 64-bit integer counter across up to 16 ``EventFdEntry`` slots (``MAX_EVENTFDS``) in ``EVENTFD_TABLE``.

Operational Semantics
---------------------

Created via ``sys_eventfd`` (Syscall 50), the returned file descriptor supports standard ``read()``, ``write()`` and ``epoll`` operations:

* **Write Operations**: An 8-byte buffer containing a ``uint64_t`` value is written. The kernel adds this value to the internal counter using checked addition. Writing ``0xFFFFFFFFFFFFFFFF`` (``u64::MAX``) is rejected with ``-EINVAL``. If addition would cause counter overflow beyond ``0xFFFFFFFFFFFFFFFE``, the write blocks or returns ``-EAGAIN`` in non-blocking mode.
* **Read Operations**: An 8-byte buffer is provided. If the internal counter is non-zero, the read returns the current counter value and resets the internal counter to 0 (or decrements by 1 if ``EFD_SEMAPHORE`` is active). If the counter is 0, the read blocks until a write occurs.

Flags & Configuration
---------------------

* ``EFD_NONBLOCK``: Configures non-blocking I/O mode on the descriptor.
* ``EFD_CLOEXEC``: Sets the close-on-exec flag on the allocated descriptor.
* ``EFD_SEMAPHORE``: Provides semaphore-style decrements on read instead of counter resets.
