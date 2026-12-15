.. SPDX-License-Identifier: GPL-2.0-only

Virtual Memory Areas (VMAs) & Memory Mapping
============================================

VMA Abstraction & Tracking
--------------------------

Every user process address space maintains an organized collection of Virtual Memory Areas (VMAs) defined in ``crates/mem/src/vmm/area.rs``. VMAs represent contiguous virtual address spans sharing common access permissions and backing storage sources:

VMA Properties & Invariants
---------------------------

.. list-table::
   :header-rows: 1
   :widths: 20 20 60

   * - Field
     - Type
     - Description & Invariants
   * - ``pml4_phys``
     - ``u64``
     - Root page-table physical address owning this mapping (or 0 for shared template).
   * - ``start``
     - ``u64``
     - Page-aligned starting virtual address of the mapping.
   * - ``end``
     - ``u64``
     - Page-aligned exclusive ending virtual address of the mapping.
   * - ``prot``
     - ``u32``
     - Hardware protection bitmask (``PROT_READ``, ``PROT_WRITE``, ``PROT_EXEC``).
   * - ``flags``
     - ``u32``
     - Mapping visibility and behavior flags (``MAP_SHARED``, ``MAP_PRIVATE``, ``MAP_ANONYMOUS``).
   * - ``file_backed``
     - ``bool``
     - Distinguishes file-backed mappings (using ``file_path``, ``file_offset`` and ``file_size``) from anonymous RAM.

Strict W^X Enforcement
----------------------

When userland applications request memory mappings via ``sys_mmap`` (Syscall 20) or modify permissions via ``sys_mprotect`` (Syscall 31), the VMA manager strictly rejects simultaneous ``PROT_WRITE | PROT_EXEC`` requests with ``-EINVAL``, preventing executable heap or stack allocations.
