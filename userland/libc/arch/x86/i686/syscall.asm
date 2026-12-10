; SPDX-License-Identifier: GPL-2.0-only
;
; Copyright (C) 2026 Moh. Ananda Firmansyah Putra
;
; This program is free software; you can redistribute it and/or modify
; it under the terms of the GNU General Public License as published by
; the Free Software Foundation; version 2 of the License.
;
; This program is distributed in the hope that it will be useful,
; but WITHOUT ANY WARRANTY; without even the implied warranty of
; MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
; GNU General Public License for more details.

; Variadic Syscall Dispatch Trampoline for i686 Userland

global syscall

section .text
syscall:
    ; Preserve callee-saved GP registers used by int 0x80 register ABI
    push ebx
    push esi
    push edi
    push ebp

    mov eax, [esp + 20] ; num
    mov ebx, [esp + 24] ; a1
    mov ecx, [esp + 28] ; a2
    mov edx, [esp + 32] ; a3
    mov esi, [esp + 36] ; a4
    mov edi, [esp + 40] ; a5
    mov ebp, [esp + 44] ; a6
    int 0x80

    pop ebp
    pop edi
    pop esi
    pop ebx
    ret
