.. SPDX-License-Identifier: GPL-2.0-only

Asynchronous I/O Engine (io_uring)
==================================

Overview & Architecture
-----------------------

Keira incorporates a bare-metal, Linux-compatible ``io_uring`` asynchronous I/O runtime engine implemented in ``crates/ipc/src/uring``. It enables high-throughput, low-latency block, file and IPC streaming without incurring traditional system call trap overhead on every operation.

The runtime eliminates context switch costs through lock-free ring buffers mapped concurrently into both supervisor and user virtual address spaces:

* **Submission Queue (SQ)**: Ring buffer populated by userland applications containing 64-byte Submission Queue Entries (``struct io_uring_sqe``).
* **Completion Queue (CQ)**: Ring buffer populated by the kernel containing 16-byte Completion Queue Entries (``struct io_uring_cqe``).

Virtual Memory Mapping & Isolation
----------------------------------

To protect kernel memory from unauthorized user mutation, Keira enforces strict virtual memory isolation:

1. **Dedicated User Page Mappings**: Rather than exposing internal kernel structures, each allocated ``io_uring`` instance provisions two private 4 KiB physical frames from the buddy allocator.
2. **Canonical Virtual Address Placement**: On ``x86_64``, the SQ ring is mapped at base virtual address ``0x0000_6800_0000 + slot * 0x2000``, while the CQ ring is mapped immediately adjacent at ``user_sq_va + 0x1000``.
3. **Paging Permission Controls**: Mapped with ``PAGE_USER | PAGE_WRITABLE | PAGE_PRESENT | PAGE_NO_EXECUTE``, ensuring strict compliance with hardware W^X invariants.
4. **Lifecycle Teardown**: When the ring file descriptor is closed (``sys_close``) or the owning task exits, ``cleanup_rings_for_pid()`` safely unmaps both user virtual pages, executes CPU TLB shootdowns (``invlpg``) and returns the physical frames to the page allocator.
5. **i686 Flat-Mode Rings**: The 32-bit ``i686`` target runs with ``CR0.PG = 0`` and a single flat address space. For that target, ``setup_ring_ext()`` exposes the per-ring kernel BSS SQE/CQE backing arrays directly as the Ring 3 ``sq_off.user_addr`` and ``cq_off.user_addr`` pointers (no page-table mapping or frame allocation), while still returning normal 32-bit ``sq_entries``/``cq_entries`` parameters and supporting the same submission/completion lifecycle.

Supported Operations & Opcodes
------------------------------

The submission engine processes active opcodes in FIFO order:

.. list-table::
   :header-rows: 1
   :widths: 20 15 65

   * - Opcode Constant
     - Numeric ID
     - Description & Semantics
   * - ``IORING_OP_NOP``
     - 0
     - Non-operational probe used for benchmarking submission queue latency.
   * - ``IORING_OP_FSYNC``
     - 3
     - Barrier writeback of modified page cache lines to underlying physical storage.
   * - ``IORING_OP_CLOSE``
     - 19
     - Asynchronous descriptor reclamation, pipe reference decrement and advisory lock release.
   * - ``IORING_OP_READ``
     - 22
     - Asynchronous file descriptor read into validated user-space destination buffer.
   * - ``IORING_OP_WRITE``
     - 23
     - Asynchronous file descriptor write from validated user-space source buffer.

Additional Linux-compatible SQE constants (``IORING_OP_READV = 1``, ``IORING_OP_WRITEV = 2``, ``IORING_OP_POLL_ADD = 6``, ``IORING_OP_TIMEOUT = 11`` and ``IORING_OP_STATX = 21``) are declared in ``crates/ipc/src/uring/engine.rs``.
