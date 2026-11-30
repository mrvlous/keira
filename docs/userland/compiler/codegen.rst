.. SPDX-License-Identifier: GPL-2.0-only

KCC Machine Code Generation Engine
==================================

Target Architectures & Code Emitters
------------------------------------

The code generator in ``userland/toolchain/kcc/codegen/`` translates AST expressions directly into native x86 machine instructions without an intermediate assembly phase:

Dual-Architecture Calling Conventions
-------------------------------------

1. **x86_64 Long Mode (System V AMD64 ABI)**:

   * Function parameters 1 through 6 are passed in registers: ``RDI``, ``RSI``, ``RDX``, ``RCX``, ``R8`` and ``R9``.
   * Function return values are placed in ``RAX``.
   * Stack frames maintain 16-byte alignment prior to ``call`` instructions.

2. **i686 Protected Mode (CDECL ABI)**:

   * Function arguments are pushed onto the stack in reverse order (right-to-left).
   * Caller cleans up stack arguments upon return via ``add esp, N``.
   * Function return values are placed in ``EAX``.
