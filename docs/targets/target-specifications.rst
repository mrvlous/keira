.. SPDX-License-Identifier: GPL-2.0-only

Build System & Compilation Pipeline
===================================

Keira Kernel employs a unified, multi-stage compilation pipeline orchestrated by a non-recursive ``Makefile``, building pure ``#![no_std]`` Rust kernel crates, low-level x86 assembly, userland C runtime libraries and generating bootable ISOs and disk images.

Complete Compilation Pipeline
=============================

.. code-block:: text

   graph TD
       subgraph Assembly Bootstrap
           ASM_HDR["arch/x86/common/boot/multiboot2_header.asm"] --> NASM["NASM (Elf32/Elf64)"]
           ASM_BOOT["arch/x86/*/boot/*.asm"] --> NASM
           ASM_ISR["arch/x86/*/kernel/*.asm"] --> NASM
           NASM --> ASM_OBJ["build/x86/<arch>/obj/*.asm.o"]
       end

       subgraph Rust Kernel Crates
           RUST_CRATES["crates/* (12 Hyper-Modular Crates)"] --> CARGO["Cargo (-Zbuild-std)"]
           TARGET_SPEC["targets/x86/<arch>/<arch>-keira-none.json"] --> CARGO
           CARGO --> KERNEL_LIB["target/<arch>-keira-none/release/libkeira_kernel.a"]
       end

       subgraph Autonomous Userland Runtime
           USER_MAKE["userland/Makefile (Autonomous Orchestrator)"] --> USER_CRT["crt0.o & libc.a"]
           USER_MAKE --> USER_BINS["58 Userland Binaries & Tests"]
           USER_BINS --> USER_ELFS["build/x86/<arch>/staging/fs_root/bin/*"]
       end

       ASM_OBJ --> LINKER["GNU ld Linker (-T linker.ld)"]
       KERNEL_LIB --> LINKER
       LINKER --> KERNEL_ELF["build/x86/<arch>/bin/vmkeira"]
       KERNEL_ELF --> SYSMAP["build/x86/<arch>/System.map"]

       USER_ELFS --> TAR["tar (USTAR format)"]
       TAR --> INITRD["build/x86/<arch>/disk/initramfs.img"]

       KERNEL_ELF --> GRUB["grub-mkrescue / xorriso"]
       INITRD --> GRUB
       GRUB --> ISO["build/x86/<arch>/iso/keira-<version>-<arch>.iso"]

Multi-Architecture Compilation Matrix
=====================================

Keira provides native support for both 64-bit Long Mode (``x86_64``) and 32-bit Protected Mode (``i686``):

.. list-table::
   :header-rows: 1
   :widths: 20 43 22 15

   * - Architecture
     - Target Spec File
     - Default Build Command
     - Fast Run Target
   * - **x86_64** (Default)
     - ``targets/x86/x86_64/x86_64-keira-none.json``
     - ``make`` (or ``make all``)
     - ``make run``
   * - **i686** (32-bit)
     - ``targets/x86/i686/i686-keira-none.json``
     - ``make ARCH=i686 all``
     - ``make run-32``
   * - **Dual Matrix**
     - Both architectures simultaneously
     - ``make full``
     - ``make test-all``

Cargo Target Specifications & Compiler Flags
============================================

Because Keira runs directly on bare metal without an underlying host kernel, it uses custom JSON target specifications located in ``targets/x86/``:

Key Compiler Flags (Make Invocations):
---------------------------------------

* ``-Zjson-target-spec``: Enables loading of custom target definition files without requiring upstream Rust compiler target additions.
* ``-Zbuild-std=core,compiler_builtins``: Compiles pure ``core`` and ``compiler_builtins`` from source for the target architecture.
* ``-Zbuild-std-features=compiler-builtins-mem``: Enables optimized memory primitives (``memcpy``, ``memset``, ``memmove``) implemented directly in the core compiler intrinsics.
* ``panic = "abort"``: Disables complex stack unwinding tables and landing pads, keeping binary footprints compact and deterministic.
* ``lto = true``: Link-Time Optimization performs cross-crate dead code elimination and aggressive function inlining across all 12 kernel crates.

Comprehensive Make Targets Inventory
====================================

The ``Makefile`` defines a complete developer interface for compilation, emulation, code formatting, static analysis and verification:

.. list-table::
   :header-rows: 1
   :widths: 23 200 18

   * - Make Target
     - Description
     - Preflight Guard
   * - ``make all``
     - Builds assembly, kernel binary, userland binaries, initrd and bootable ISO for active ``ARCH``.
     - ``preflight``
   * - ``make kernel``
     - Compiles only the Ring 0 ELF kernel binary (``vmkeira``) and ``System.map`` without packaging.
     - ``preflight``
   * - ``make kernel-iso``
     - Builds pure kernel bootable ISO without compiling userland binaries (``USERLAND=0``).
     - ``preflight``
   * - ``make iso``
     - Packages the GRUB Multiboot2 bootable ISO image for active ``ARCH``.
     - ``preflight``
   * - ``make disk``
     - Creates and populates the FAT16 root (``disk.img``), EXT4 (``ext4.img``) and swap (``swap.img``) disk images.
     - ``preflight``
   * - ``make initrd``
     - Builds the USTAR ``initramfs.img`` archive from the staged root filesystem (aliases: ``initramfs``).
     - ``preflight``
   * - ``make user``
     - Delegates to ``userland/Makefile`` to build all userland runtime libraries and binaries.
     - ``preflight``
   * - ``make libc``
     - Builds the freestanding userland C standard library archive (``libc.a``).
     - ``preflight``
   * - ``make full``
     - Symmetrically builds complete kernel releases, disk images and ISOs for both ``x86_64`` and ``i686`` (alias: ``fll``).
     - ``preflight``
   * - ``make menuconfig``
     - Launches interactive curses-based visual configuration editor (``mconf.py``) and updates ``include/generated/autoconf.h``.
     - None
   * - ``make defconfig``
     - Generates baseline configuration (``.config``) from ``arch/x86/configs/$(ARCH)_defconfig`` and updates ``include/generated/autoconf.h`` (alias: ``full_defconfig``).
     - None
   * - ``make pure_defconfig``
     - Generates pure freestanding Ring 0 configuration (``.config``) from ``arch/x86/configs/pure_defconfig`` without userland (``CONFIG_USERLAND=n``, alias: ``kernel_defconfig``).
     - None
   * - ``make savedefconfig``
     - Generates minimal configuration diff against default symbols to ``defconfig``.
     - None
   * - ``make oldconfig``
     - Validates and refreshes existing ``.config`` and synchronizes ``include/generated/autoconf.h``.
     - None
   * - ``make headers_install``
     - Exports Ring 3 system call and POSIX headers to ``include/uapi/``.
     - None
   * - ``make preflight``
     - Validates presence of 15 core build utilities (``nasm``, ``gcc``, ``ld``, ``cargo``, ``rustc``, ``grub-mkrescue``, ``xorriso``, ``mkfs.fat``, ``mkfs.ext4``, ``mkswap``, ``mmd``, ``mcopy``, ``tar``, ``dd``, ``python3``). Halts with copy-paste host commands on failure.
     - None
   * - ``make preflight-qemu``
     - Validates presence of QEMU hypervisor binaries for current target architecture.
     - None
   * - ``make preflight-format``
     - Validates formatting tools (``cargo fmt``, ``clang-format``).
     - None
   * - ``make preflight-lint``
     - Validates static analysis tools (``clang-tidy``).
     - None
   * - ``make check``
     - Diagnostic checklist of all 19 build, emulation, formatting and linting tools with copy-paste installation commands on missing items.
     - None
   * - ``make run``
     - Boots active architecture in QEMU with AHCI SATA, Intel e1000 networking, multi-core SMP (``-smp $(CONFIG_QEMU_CPUS)``, default 2) and serial redirection (aliases: ``run-64``, ``run-x86_64``).
     - ``preflight-qemu``
   * - ``make run-32``
     - Boots pure 32-bit ``i686`` kernel in QEMU (alias: ``run-i686``).
     - ``preflight-qemu``
   * - ``make run SMP=4``
     - Boots active architecture in QEMU with 4-core Symmetric Multiprocessing enabled.
     - ``preflight-qemu``
   * - ``make run-bare``
     - Launches pure Ring 0 kernel in QEMU without userland disk, directly entering supervisor console.
     - ``preflight-qemu``
   * - ``make debug``
     - Launches Keira in QEMU debug mode waiting for a GDB server on ``:1234``.
     - ``preflight-qemu``
   * - ``make qemu-net``
     - Launches Keira in QEMU with Intel e1000 NIC emulation.
     - ``preflight-qemu``
   * - ``make test``
     - Executes automated headless QEMU smoke test (``scripts/selftests/qemu_smoke.py``) for current architecture.
     - ``preflight-qemu``
   * - ``make test-all``
     - Executes headless automated test harness across both ``x86_64`` and ``i686`` architectures sequentially.
     - ``preflight-qemu``
   * - ``make test-kbuild``
     - Runs unit tests for the Kconfig engine and Kbuild primitives (``scripts/kconfig/tests/runner.py``).
     - None
   * - ``make test-smoke``
     - Executes host-side unit tests for the QEMU smoke-test and E2E harnesses (``scripts/selftests/tests/runner.py``).
     - None
   * - ``make test-unit``
     - Executes Kconfig tests, QEMU smoke-runner tests and workspace Rust unit tests.
     - ``test-kbuild``, ``test-smoke``
   * - ``make test-e2e``
     - Runs the full dual-architecture QEMU E2E verification suite (``scripts/selftests/e2e_suite.py``).
     - ``preflight-qemu``
   * - ``make format``
     - Formats all Rust crates (``cargo fmt``) and all userland C code (``clang-format``).
     - ``preflight-format``
   * - ``make lint``
     - Runs ``clang-tidy`` across all userland C sources and lints the documentation tree.
     - ``preflight-lint``
   * - ``make user-format``
     - Formats all userland C source and header files (``clang-format``).
     - ``preflight-format``
   * - ``make user-lint``
     - Runs static analysis on userland C code using ``clang-tidy``.
     - ``preflight-lint``
   * - ``make user-size``
     - Displays sizes of the userland library and compiled executables.
     - None
   * - ``make user-test``
     - Verifies userland diagnostic and ABI test binaries.
     - None
   * - ``make user-info``
     - Displays userland architecture and toolchain configuration.
     - None
   * - ``make docs``
     - Compiles complete HTML technical documentation via Sphinx into ``docs/_build/html/`` (alias: ``htmldocs``).
     - None
   * - ``make docs-lint``
     - Runs documentation style guide and SPDX linter across all ReST files (alias: ``docs-check``).
     - None
   * - ``make docs-clean``
     - Removes generated Sphinx documentation build artifacts.
     - None
   * - ``make docs-info``
     - Displays Sphinx toolchain environment and documentation metrics.
     - None
   * - ``make docs-linkcheck``
     - Verifies external documentation hyperlinks.
     - None
   * - ``make pdfdocs``
     - Compiles PDF technical documentation via LaTeX builder.
     - None
   * - ``make size``
     - Displays kernel binary size and section breakdown.
     - None
   * - ``make objdump``
     - Dumps kernel ELF section headers and layout.
     - None
   * - ``make bloat``
     - Compares kernel binary symbol sizes (``PREV=<old_bin> CURR=<new_bin>``).
     - None
   * - ``make faddr2line``
     - Translates a fault address to a source location (``ADDR=<addr|sym+offset>``).
     - None
   * - ``make info``
     - Displays build configuration and toolchain versions.
     - None
   * - ``make help``
     - Lists all available Makefile targets and supported variables.
     - None
   * - ``make clean``
     - Removes all build output directories (``build/``), compiled objects, disk images and cargo build artifacts.
     - None
   * - ``make mrproper``
     - Cleans repository to pristine state, removing build artifacts, ``.config`` and exported UAPI headers (alias: ``distclean``).
     - None

Build Output Hierarchy
======================

Compilation artifacts are strictly isolated in ``build/`` by architecture:

.. code-block:: text

   build/
   └── x86/
       ├── i686/
       │   ├── bin/               # vmkeira kernel ELF binary
       │   ├── disk/              # initramfs.img, ext4.img, swap.img and disk.img
       │   ├── iso/               # keira-<version>-i686.iso and keira-<version>-bare-i686.iso
       │   ├── obj/               # compiled *.asm.o object files
       │   ├── System.map         # kernel symbol address map
       │   └── userland/          # libc.a, crt0.o and 58 userland ELF binaries
       └── x86_64/
           ├── bin/               # vmkeira kernel ELF binary
           ├── disk/              # initramfs.img, ext4.img, swap.img and disk.img
           ├── iso/               # keira-<version>-x86_64.iso and keira-<version>-bare-x86_64.iso
           ├── obj/               # compiled *.asm.o object files
           ├── System.map         # kernel symbol address map
           └── userland/          # libc.a, crt0.o and 58 userland ELF binaries

Boot Media & Volume Labels
==========================

Hybrid BIOS/UEFI ISO images generated via ``grub-mkrescue`` use strict ECMA-119 (ISO 9660) uppercase volume identifiers (``A-Z``, ``0-9`` and ``_`` within the 32-byte limit) alongside matching disk labels:

* **Standard ISO Volume ID**: ``KEIRA_<VER>_<ARCH>`` (e.g. ``KEIRA_0_11_0_X86_64``, ``KEIRA_0_11_0_I686``).
* **Bare Ring 0 ISO Volume ID**: ``KEIRA_<VER>_BARE_<ARCH>`` (e.g. ``KEIRA_0_11_0_BARE_X86_64``, ``KEIRA_0_11_0_BARE_I686``).
* **GRUB & PVD Metadata**: ``--product-name="Keira"``, ``--product-version="$(VERSION)"`` and ``-appid "Keira $(VERSION) ($(ARCH))"``.
* **Disk Image Labels**: FAT16 root image uses ``KEIRA_FAT16`` and EXT4 image uses ``KEIRA_EXT4_ROOT``.

Host Environment Compatibility
==============================

The build system includes automatic environment detection:

* **GRUB Detection**: Automatically detects ``grub-mkrescue`` (Arch Linux, Debian/Ubuntu) or ``grub2-mkrescue`` (Fedora, openSUSE).
* **Deterministic Shell**: Explicit ``SHELL := /bin/bash`` guarantees POSIX parameter expansion and error propagation regardless of ``/bin/sh`` symlink target.
* **Portable Escapes**: ``printf`` calls avoid non-portable hex sequences (``\x02``) in favor of standard octal escapes (``\002``).
