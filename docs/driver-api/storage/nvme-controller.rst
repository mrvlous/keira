.. SPDX-License-Identifier: GPL-2.0-only

Non-Volatile Memory Express Driver (NVMe)
=========================================

Architecture & PCI Express Interface
------------------------------------

The NVMe block storage driver in ``crates/io/src/storage/nvme.rs`` supports high-performance solid-state drives adhering to the NVM Express specification across PCI Express lanes (PCI Class ``0x01``, Subclass ``0x08``, Interface ``0x02``).

Queue Pair Organization
-----------------------

NVMe hardware coordinates data transfers using host-memory queue pairs:

1. **Admin Submission & Completion Queue (ASQ / ACQ)**: Used exclusively for device initialization, controller identification, namespace discovery and feature configuration.
2. **I/O Submission & Completion Queues (IOSQ / IOCQ)**: High-performance queues dedicated to read and write commands. Commands occupy 64 contiguous bytes in the SQ and completions occupy 16 contiguous bytes in the CQ.

Doorbell Register Synchronization
---------------------------------

* **Submission Doorbell**: The driver writes the latest SQ tail index to the corresponding controller doorbell register, notifying the hardware controller of pending requests.
* **Completion Doorbell**: The driver writes the latest CQ head index to signal that completed entries have been consumed, preventing queue overflow.
