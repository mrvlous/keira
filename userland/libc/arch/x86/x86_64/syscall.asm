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

; Variadic Syscall Dispatch Trampoline for x86_64 Userland

global syscall

section .text
syscall:
    ; Map SysV AMD64 arguments (num, a1..a6) to Keira syscall ABI registers
    mov rax, rdi        ; num
    mov rdi, rsi        ; a1
    mov rsi, rdx        ; a2
    mov rdx, rcx        ; a3
    mov r10, r8         ; a4
    mov r8, r9          ; a5
    mov r9, [rsp + 8]   ; a6
    syscall
    ret
