.. SPDX-License-Identifier: GPL-2.0-only

C Runtime Startup (crt0.asm)
============================

The C runtime initialization stub provides the entry point for all userland ELF executables executing in Ring 3.

Process Startup Protocol
========================

When the kernel loader (``crates/fs/src/elf/loader.rs``) parses an ELF binary and creates a new Ring 3 task:

1. The kernel pushes ``argc``, ``argv``, ``envp`` and the ``auxv`` vector onto the userland stack.
2. The instruction pointer is set to the ELF entry address (``_start``).
3. ``crt0.asm`` retrieves arguments from the stack, initializes the global ``environ`` pointer, extracts ``AT_RANDOM`` to seed ``__stack_chk_guard``, aligns the stack to a 16-byte boundary and calls ``main(argc, argv, envp)``.
4. Upon return from ``main()``, ``crt0.asm`` invokes ``exit(retval)`` via the ``SYS_EXIT`` system call (vector 2).

i686 Implementation (userland/libc/arch/x86/i686/crt0.asm)
==========================================================

.. code-block:: text

   global _start
   extern main
   extern exit
   extern environ
   extern __stack_chk_guard

   section .text
   _start:
       xor ebp, ebp

       add esp, 4
       mov eax, [esp]          ; argc
       mov edx, [esp + 4]      ; argv
       mov ecx, [esp + 8]      ; envp

       mov [environ], ecx

       ; Scan past envp to locate auxv table
       mov esi, ecx
   .find_auxv:
       cmp dword [esi], 0
       lea esi, [esi + 4]
       jne .find_auxv

       ; Scan auxv pairs for AT_RANDOM (25)
   .scan_auxv:
       mov edi, [esi]
       test edi, edi
       jz .auxv_done
       cmp edi, 25
       jne .next_auxv
       mov ebx, [esi + 4]
       test ebx, ebx
       jz .auxv_done
       mov ebx, [ebx]
       test ebx, ebx
       jz .auxv_done
       mov [__stack_chk_guard], ebx
       jmp .auxv_done
   .next_auxv:
       add esi, 8
       jmp .scan_auxv
   .auxv_done:

       ; Align stack pointer to 16 bytes
       and esp, -16

       ; Push arguments for main(argc, argv, envp) with 4-byte pad for CDECL call alignment
       sub esp, 4
       push ecx                ; envp
       push edx                ; argv
       push eax                ; argc
       call main

       push eax                ; exit code
       call exit

   .hang:
       pause
       jmp .hang

x86_64 Implementation (userland/libc/arch/x86/x86_64/crt0.asm)
==============================================================

.. code-block:: text

   global _start
   extern main
   extern exit
   extern environ
   extern __stack_chk_guard

   section .text
   _start:
       xor rbp, rbp

       pop rdi                 ; argc -> 1st arg (RDI)
       mov rsi, rsp            ; argv -> 2nd arg (RSI)

       ; Calculate envp: RDX = &argv[argc + 1]
       mov rax, rdi
       inc rax
       shl rax, 3
       lea rdx, [rsi + rax]    ; envp -> 3rd arg (RDX)
       mov [rel environ], rdx

       ; Scan past envp to locate auxv table
       mov rcx, rdx
   .find_auxv:
       cmp qword [rcx], 0
       lea rcx, [rcx + 8]
       jne .find_auxv

       ; Scan auxv pairs for AT_RANDOM (25)
   .scan_auxv:
       mov r8, [rcx]
       test r8, r8
       jz .auxv_done
       cmp r8, 25
       jne .next_auxv
       mov r9, [rcx + 8]
       test r9, r9
       jz .auxv_done
       mov r10, [r9]
       test r10, r10
       jz .auxv_done
       mov [rel __stack_chk_guard], r10
       jmp .auxv_done
   .next_auxv:
       add rcx, 16
       jmp .scan_auxv
   .auxv_done:

       ; 16-byte stack alignment
       and rsp, -16
       call main

       mov rdi, rax            ; exit status
       call exit

   .hang:
       pause
       jmp .hang
