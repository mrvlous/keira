.. SPDX-License-Identifier: GPL-2.0-only

i686 Protected Mode Flat Memory Layout
========================================

Address Space Organization
--------------------------

On 32-bit i686 systems, Keira operates in flat 32-bit Protected Mode (``CR0.PE = 1``, ``CR0.PG = 0``) with identity physical addressing across the lower address space:

.. list-table::
   :header-rows: 1
   :widths: 30 25 45

   * - Linear Address Range
     - Designation
     - Usage & Access Model
   * - ``0x0000_0000 .. 0x0000_FFFF``
     - Low IVT / Guard Region
     - Real-mode BIOS vectors, BDA and unmapped null guard (``USER_MIN_ADDR = 0x10000``).
   * - ``0x0010_0000 .. 0x00FF_FFFF``
     - Kernel Text, Data & Heap
     - Freestanding 32-bit kernel image linked at ``1 MiB`` (``arch/x86/i686/linker.ld``).
   * - ``0x0100_0000 .. 0x03FF_FFFF``
     - User ELF & Heap (Ring 3)
     - 32-bit Ring 3 binaries linked at ``0x0100_0000`` (16 MiB) and ``brk`` heap.
   * - ``0x0400_0000 .. 0x06FF_FFFF``
     - VMA ``mmap`` Arena
     - Dynamic userland ``mmap`` allocations (``MMAP_START .. MMAP_END``).
   * - ``0x07F8_0000 .. 0x07FF_F000``
     - User Stack Window
     - Ring 3 user stack region (``USER_STACK_BOTTOM .. USER_STACK_TOP``).

Segmentation & Privilege Enforcement
------------------------------------

Because hardware paging is disabled in the ``i686`` target profile, isolation and privilege transitions rely on flat 32-bit GDT segments (Ring 0 selectors ``0x08``/``0x10``; Ring 3 selectors ``0x1B``/``0x23``), ``TSS.esp0`` stack switching and software pointer bounds checks in ``validate_user_ptr()``.

Process Image Snapshots
-----------------------

Because all tasks share the single flat linear address space, the i686 scheduler implements ``fork()`` and ``clone()`` by snapshotting the current user image. Process image slots live in kernel BSS below the fixed user base (``MAX_MEM_SLOTS = 4``, ``MAX_SNAP_PAGES = 160`` per slot) and store the ELF image, heap break range, stack window and VMA table in ``crates/task/src/scheduler/i686_mem.rs``. On context switch, the outgoing slot is captured and the incoming slot restored; ``CLONE_VM`` / ``CLONE_THREAD`` share the owning process's slot while a plain ``fork()`` copies the snapshot into a new slot.
