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
   * - ``start``
     - ``u64``
     - Page-aligned starting virtual address of the mapping.
   * - ``end``
     - ``u64``
     - Page-aligned exclusive ending virtual address of the mapping.
   * - ``flags``
     - ``u32``
     - Hardware permission bitmask (``PROT_READ``, ``PROT_WRITE``, ``PROT_EXEC``).
   * - ``vma_type``
     - ``VmaType``
     - Classification (Anonymous RAM, File-backed or Memory-mapped I/O).

Strict W^X Enforcement
----------------------

When userland applications request memory mappings via ``sys_mmap`` (Syscall 20) or modify permissions via ``sys_mprotect`` (Syscall 31), the VMA manager strictly rejects simultaneous ``PROT_WRITE | PROT_EXEC`` requests with ``-EINVAL``, preventing executable heap or stack allocations.
