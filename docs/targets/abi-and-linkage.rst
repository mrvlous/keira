.. SPDX-License-Identifier: GPL-2.0-only

ELF Linker Scripts (linker.ld)
==============================

Linker scripts dictate the virtual memory placement of userland binaries, ensuring compatibility with the kernel's virtual memory manager and demand paging.

i686 Virtual Memory Layout (userland/libc/arch/x86/i686/linker.ld)
==================================================================

Userland binaries for 32-bit x86 are linked to load at virtual base ``0x01000000`` (16 MiB), with W^X ``PHDRS`` separating read-execute code/rodata from read-write data:

.. code-block:: text

   OUTPUT_FORMAT("elf32-i386")
   ENTRY(_start)

   PHDRS {
       text PT_LOAD FLAGS(5); /* Read + Execute */
       data PT_LOAD FLAGS(6); /* Read + Write */
   }

   SECTIONS {
       . = 0x01000000;

       .text : {
           *(.text)
           *(.text.*)
           *(.rodata)
           *(.rodata.*)
       } :text

       . = ALIGN(0x1000);

       .data : {
           *(.data)
           *(.data.*)
           *(.got)
           *(.got.plt)
       } :data

       .bss : {
           *(.bss)
           *(.bss.*)
           *(COMMON)
       } :data

       /DISCARD/ : {
           *(.comment)
           *(.note.gnu.build-id)
       }
   }

x86_64 Virtual Memory Layout (userland/libc/arch/x86/x86_64/linker.ld)
======================================================================

Userland binaries for 64-bit x86_64 are linked to load at virtual base ``0x40000000`` (1 GiB), with W^X ``PHDRS`` separating read-execute code/rodata from read-write data:

.. code-block:: text

   ENTRY(_start)

   PHDRS {
       text PT_LOAD FLAGS(5); /* PF_R | PF_X (Read + Execute) */
       data PT_LOAD FLAGS(6); /* PF_R | PF_W (Read + Write) */
   }

   SECTIONS {
       . = 0x40000000;

       .text : {
           *(.text)
           *(.text.*)
           *(.rodata)
           *(.rodata.*)
       } :text

       . = ALIGN(0x1000);

       .data : {
           *(.data)
           *(.data.*)
       } :data

       .bss : {
           *(.bss)
           *(.bss.*)
           *(COMMON)
       } :data

       /DISCARD/ : {
           *(.comment)
           *(.note.gnu.build-id)
       }
   }
