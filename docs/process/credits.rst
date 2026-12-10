.. SPDX-License-Identifier: GPL-2.0-only

Credits & Upstream Acknowledgements
===================================

This page summarizes individuals, communities and upstream specifications credited in the repository root ``CREDITS`` file that inspired or formed the technical foundations of Keira Kernel.

Contributors
------------

.. list-table::
   :header-rows: 1
   :widths: 28 24 28 20

   * - Name
     - Role
     - Contact & Profile
     - Location
   * - Moh. Ananda Firmansyah Putra
     - Founder and Lead Kernel Architect
     - ``mrvlous@proton.me`` (`GitHub <https://github.com/mrvlous>`__)
     - Indonesia
   * - Verdyan Arda
     - Automated QEMU boot smoke testing and validation
     - ``verdyanarda@gmail.com`` (`GitHub <https://github.com/kingard888>`__)
     - Indonesia

Upstream Foundations & Specifications
-------------------------------------

- **Linux Kernel Developers & Linus Torvalds** (https://www.kernel.org): Architectural inspiration, POSIX system call design, VFS abstractions and documentation conventions.
- **Dennis Ritchie, Ken Thompson & Bell Labs**: Creation of the C programming language and foundational Unix design principles.
- **GNU Project & Free Software Foundation** (https://www.gnu.org): GNU General Public License version 2 (``GPL-2.0-only``), GCC toolchain and POSIX userland specifications.
- **Rust Language & Compiler Team** (https://www.rust-lang.org): Bare-metal ``#![no_std]`` freestanding kernel development capabilities.
- **LLVM / Clang Project** (https://llvm.org): LLVM compiler infrastructure, ``clang-format`` and ``clang-tidy`` static analysis tooling.
- **Intel Corporation & AMD**: x86_64 / AMD64 Software Developer Manuals, Local APIC / IOAPIC architectures and virtualization specifications.
- **POSIX, IEEE & The Open Group** (https://www.opengroup.org): POSIX.1 standard and Single UNIX Specification API conventions.
- **Internet Engineering Task Force (IETF)** (https://www.ietf.org): Open protocol standards across Keira's TCP/IP and TLS 1.3 stack (RFC 791, RFC 792, RFC 768, RFC 793, RFC 1035, RFC 2131, RFC 8446).
- **Linux Man-Pages Project** (https://www.kernel.org/doc/man-pages/): System call and POSIX C library API references.
- **OSDev Community** (https://wiki.osdev.org): Hardware reference documentation and bare-metal OS engineering guides.
- **GNU GRUB, NASM & QEMU Projects**: Multiboot2 bootable ISO tooling, x86/x86_64 assembly compilation and full-system hardware emulation.

See the canonical repository ``CREDITS`` file for complete plaintext entries and field definitions.
