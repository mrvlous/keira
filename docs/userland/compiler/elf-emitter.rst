.. SPDX-License-Identifier: GPL-2.0-only

KCC ELF Executable Binary Emitter
=================================

Executable Generation & W^X Enforcement
---------------------------------------

The binary writer in ``userland/toolchain/kcc/elf/writer.c`` generates standalone, statically-linked ELF executables adhering to the Executable and Linkable Format (ELF) standard:

* **ELFCLASS64 (x86_64)**: Emits 64-bit ELF headers with ``e_machine = 0x3E`` (EM_X86_64) and base virtual address ``0x40000000``.
* **ELFCLASS32 (i686)**: Emits 32-bit ELF headers with ``e_machine = 0x03`` (EM_386) and base virtual address ``0x01000000``.

Strict W^X Segment Separation
-----------------------------

To comply with the kernel's hardware W^X mitigations, the emitter generates two distinct ``PT_LOAD`` program headers:

1. **Code Segment (``PF_R | PF_X``)**: Contains the ELF header and compiled machine code instructions. Mapped strictly as Read-Only Executable.
2. **Data Segment (``PF_R | PF_W``)**: Contains global variables and static string literals. Offset and virtual address are aligned to a 4096-byte page boundary, mapped strictly as Read-Write No-Execute.
