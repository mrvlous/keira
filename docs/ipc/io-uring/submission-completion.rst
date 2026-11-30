.. SPDX-License-Identifier: GPL-2.0-only

Submission & Completion Ring Queues
===================================

Ring Data Structures
--------------------

The submission and completion queues operate as lock-free circular ring buffers synchronized via atomic head and tail indices:

Submission Queue Entry (SQE)
~~~~~~~~~~~~~~~~~~~~~~~~~~~~

Each SQE occupies 64 contiguous bytes:

.. code-block:: c

   struct io_uring_sqe {
       uint8_t   opcode;        /* Operation opcode (IORING_OP_*) */
       uint8_t   flags;         /* IOSQE_* operational flags */
       uint16_t  ioprio;        /* I/O priority level */
       int32_t   fd;            /* Target file descriptor */
       uint64_t  off;           /* Offset into target file or socket */
       uint64_t  addr;          /* User virtual pointer to buffer */
       uint32_t  len;           /* Buffer length in bytes */
       uint32_t  rw_flags;      /* Operation-specific modifier flags */
       uint64_t  user_data;     /* Application tracking token passed to CQE */
       uint16_t  buf_index;     /* Registered buffer index */
       uint16_t  personality;   /* Security credentials personality */
       int32_t   splice_fd_in;  /* Source descriptor for splice operations */
       uint64_t  pad2[2];       /* Reserved alignment padding */
   };

Completion Queue Entry (CQE)
~~~~~~~~~~~~~~~~~~~~~~~~~~~~

Each CQE occupies 16 contiguous bytes:

.. code-block:: c

   struct io_uring_cqe {
       uint64_t  user_data;     /* Copied verbatim from submission SQE */
       int32_t   res;           /* Syscall-equivalent return code or -errno */
       uint32_t  flags;         /* Completion metadata flags */
   };

Ring Index Synchronization
--------------------------

Applications advance the submission queue tail using atomic store-release operations, while the kernel advances the submission queue head using atomic acquire semantics. Mask arithmetic maps linear monotonically increasing indices to physical array slots:

.. code-block:: text

   slot_index = index & (ring_entries - 1)

This power-of-two mask arithmetic prevents index overflow issues and allows concurrent multi-core operation without spinlock contention.
