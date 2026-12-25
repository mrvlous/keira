.. SPDX-License-Identifier: GPL-2.0-only

Milestone 45: Dynamic Stack Canary & Cryptographic Hardware Entropy
===================================================================

1. Overview & Architectural Motivation
======================================

Milestone 45 introduces dynamic, silicon-seeded stack canary protection and direct hardware entropy syscall integration into the Keira Kernel. Operating in conjunction with the hardware W^X execution mitigations (Milestone 43) and Kernel Address Space Layout Randomization (Milestone 44), dynamic stack canaries prevent stack buffer overflow exploitation and Return-Oriented Programming (ROP) payloads from corrupting saved instruction pointers.

Prior to Milestone 45, userland stack protection relied on a compile-time static sentinel (``0x595e9fbd94fda766ULL``), which left processes vulnerable to brute-force or precomputed memory overwrite attacks once discovered. Milestone 45 resolves this security gap by integrating silicon hardware entropy into the process startup pipeline:

1. **Hardware Entropy Auxiliary Vector Seeding (``crates/task/src/stack/user.rs``)**:

   - During task execution stack initialization (``setup_user_stack``), the kernel harvests 16 bytes of true cryptographic hardware entropy via ``keira_arch::cpu::get_entropy_u64()`` (on ``x86_64``) or ``keira_arch::cpu::get_entropy_u32()`` (on ``i686``).
   - The 16 random bytes are written directly onto the user stack buffer and an auxiliary vector entry (``AT_RANDOM = 25``) is placed pointing directly to this silicon-generated entropy block.

2. **Dynamic Userland C Runtime Canary (``crt0.asm`` & ``libc.a``)**:

   - The userland entry point (``crt0.asm``) scans the process auxiliary vector table for ``AT_RANDOM`` (25).
   - Upon encountering ``AT_RANDOM``, the entry code extracts the hardware entropy pointer and initializes the global runtime canary ``__stack_chk_guard`` before invoking ``main()``.
   - Each ``exec`` and fresh ``spawn_user`` stack initializes GCC-compiled binaries linked with ``crt0`` using a new unpredictable 64-bit (on ``x86_64``) or 32-bit (on ``i686``) stack canary value from silicon hardware. A forked child inherits the parent's copied memory and canary. If ``AT_RANDOM`` is absent or its first word is zero the linker-provided static fallback remains in place.

3. **Compiler Stack Protector Instrumentation (``userland/Makefile``)**:

   - All GCC-built userland C sources compile with ``-fstack-protector-strong -mstack-protector-guard=global -fno-pie -fno-pic`` for both ``x86_64`` and ``i686``.
   - The global guard mode is required because normal Ring 3 tasks run with zero ``FS``/``GS`` segment base, so the compiler default ``%fs:40`` (``x86_64``) or ``%gs:20`` (``i686``) TLS guard would fault.
   - On ``x86_64`` the guard is accessed with RIP-relative addressing; on ``i686`` with ``-fno-pic`` the guard and ``__stack_chk_fail`` resolve to absolute addresses.
   - ``__stack_chk_fail`` in ``userland/libc/src/stdlib/stack_chk.c`` writes a diagnostic to stderr and terminates the process with exit status ``134``.
   - The native ``kcc`` compiler does not emit stack protector prologues yet and produces standalone ELF images that do not link ``crt0``. Stack protector coverage therefore applies to GCC-built userland binaries and not to ``kcc`` output.

4. **Century Syscall 101: ``SYS_GETRANDOM`` (``crates/syscall``)**:

   - Implements native syscall vector 101 (``SYS_GETRANDOM``), with dual-routing support for Linux standard vector 318.
   - Enforces user memory pointer isolation via ``validate_user_ptr`` with ``EFAULT`` protection.
   - Restricts buffer requests to 32 MiB bounds with ``EINVAL`` protection.
   - Streams silicon hardware entropy safely into userland buffers using chunked copy routines (``copy_to_user``).

5. **Silicon-Backed Character Devices (``crates/fs``)**:

   - Upgrades ``/dev/random`` and ``/dev/urandom`` character device nodes in ``crates/fs/src/dev/char.rs``.
   - Replaces makeshift cycle loops with direct chunked reads from ``keira_arch::cpu::get_entropy_u32()``.

6. **Supervisor Command Suite Integration (``crates/shell``)**:

   - Adds ``rnginfo`` (alias ``entropy``) to the Ring 0 diagnostic console.
   - Inspects active hardware entropy source (``RDRAND`` silicon instruction or SplitMix64 cycle jitter mixer), entropy quality and kernel integration status (``AT_RANDOM``, ``/dev/urandom`` and Syscall 101).
   - Supports ``-v`` (verbose) flag to harvest and display a live 16-byte silicon entropy sample and CPU RNG feature flags (``RDRAND``, ``RDSEED`` and ``RDTSC``).

2. Technical Architecture & Component Interaction
=================================================

.. code-block:: text

   graph TD
       subgraph Silicon["CPU Hardware Layer"]
           CPUID["CPUID (RDRAND / RDSEED)"]
           RDRAND["Hardware Random Generator (RDRAND)"]
           TSC["CPU Cycle Counter (RDTSC Fallback)"]
       end

       subgraph ArchLayer["crates/arch: Entropy Engine"]
           Entropy["get_entropy_u32 / get_entropy_u64"]
           Mixer["SplitMix64 / XorShift Fallback"]
       end

       subgraph TaskLayer["crates/task: Stack & Auxv Subsystem"]
           StackInit["setup_user_stack()"]
           RandBytes["16-Byte Hardware Entropy Buffer"]
           AuxvTable["Auxiliary Vector (AT_RANDOM = 25)"]
       end

       subgraph UserRuntime["userland: C Runtime & crt0.asm"]
           CRT0["crt0.asm Startup Stub"]
           CanaryGuard["__stack_chk_guard (Silicon Seeded)"]
           UserFunc["GCC User Application with -fstack-protector-strong"]
       end

       subgraph SyscallLayer["crates/syscall: Century Vector 101"]
           Sys101["SYS_GETRANDOM (Native 101 / Linux 318)"]
           ValidatePtr["validate_user_ptr (EFAULT)"]
           UserCopy["copy_to_user"]
       end

       subgraph FSLayer["crates/fs: DevFS Nodes"]
           DevUrandom["/dev/urandom & /dev/random"]
       end

       subgraph ShellLayer["crates/shell: Ring 0 Supervisor Console"]
           RngInfoCmd["rnginfo / entropy [-v]"]
       end

       CPUID --> Entropy
       RDRAND --> Entropy
       TSC --> Mixer --> Entropy
       Entropy --> RandBytes
       RandBytes --> StackInit
       StackInit --> AuxvTable
       AuxvTable --> CRT0 --> CanaryGuard --> UserFunc
       Entropy --> Sys101
       ValidatePtr --> Sys101 --> UserCopy
       Entropy --> DevUrandom
       Entropy --> RngInfoCmd

3. Implementation Details
=========================

A. True Silicon Hardware Entropy Seeding for User Execution Stacks
------------------------------------------------------------------

In ``crates/task/src/stack/user.rs`` and ``crates/task/src/stack/auxv.rs``, the execution stack allocation routine creates a dedicated 16-byte random seed buffer:

- On ``x86_64``: Two 64-bit entropy words are harvested via ``keira_arch::cpu::get_entropy_u64()``.
- On ``i686``: Four 32-bit entropy words are harvested via ``keira_arch::cpu::get_entropy_u32()``.

The auxiliary vector table is positioned directly above the environment pointers on the user stack:

.. code-block:: rust

   auxv_entries[auxv_idx] = (AT_RANDOM, rand_buf_user_ptr);

B. Dynamic Userland C Runtime Canary Initialization
---------------------------------------------------

In ``userland/libc/arch/x86/x86_64/crt0.asm`` and ``userland/libc/arch/x86/i686/crt0.asm``, the initial entry point traverses the auxiliary vector table looking for ``AT_RANDOM`` (type 25). Once found:

.. code-block:: text

   .scan_auxv:
       mov r8, [rcx]
       test r8, r8
       jz .auxv_done
       cmp r8, 25
       jne .next_auxv
       mov r9, [rcx + 8]           ; Pointer to 16 bytes of hardware entropy
       test r9, r9
       jz .auxv_done
       mov r10, [r9]               ; Dereference 64-bit hardware entropy word
       test r10, r10
       jz .auxv_done
       mov [rel __stack_chk_guard], r10

The ``i686`` stub performs the equivalent scan on 32-bit words and stores the first nonzero entropy word into ``__stack_chk_guard``. This guarantees that GCC-instrumented userland functions compare their stack guards against a silicon-seeded value before ``main()`` executes.

C. Compiler Stack Protector Instrumentation
-------------------------------------------

``userland/Makefile`` enables ``-fstack-protector-strong`` with ``-mstack-protector-guard=global`` and disables position-independent code using ``-fno-pie -fno-pic`` for both architectures. The global guard is mandatory because normal Ring 3 tasks have zero ``FS``/``GS`` segment bases, which would turn TLS-relative canary loads into faults. Disassembly of built binaries confirms RIP-relative guard accesses on ``x86_64`` and absolute guard accesses on ``i686`` with calls to ``__stack_chk_fail``.

``libc.a`` provides the runtime failure handler in ``userland/libc/src/stdlib/stack_chk.c``. It emits ``*** stack smashing detected ***: terminated`` on stderr and exits with status ``134``. ``kcc`` currently emits raw ELF images with its own ``main`` entry point and no stack protector instrumentation. The canary guarantee in this document therefore covers GCC-built userland binaries and not ``kcc`` output.

D. Century Syscall 101: SYS_GETRANDOM
-------------------------------------

Syscall 101 exposes cryptographic silicon entropy directly to Ring 3 applications without requiring filesystem descriptors:

- Vector 101 (Native) and Vector 318 (Linux x86_64 standard) are routed to ``handle_getrandom(buf_ptr, buflen, flags)``.
- Validates user pointers via ``validate_user_ptr(buf_ptr, buflen, true)``, returning ``-EFAULT`` on invalid addresses.
- Restricts single-call requests to 32 MiB, returning ``-EINVAL`` on excessive lengths.
- Transfers entropy in 64-byte chunks directly to user memory via ``copy_to_user``.

E. Userland C Library Support (<sys/random.h>)
----------------------------------------------

Added standard headers and libc wrappers:

- ``userland/libc/include/sys/random.h``: Defines ``GRND_NONBLOCK``, ``GRND_RANDOM``, ``GRND_INSECURE`` and prototype ``ssize_t getrandom(void *buf, size_t buflen, unsigned int flags);``.
- ``userland/libc/src/syscall/random.c``: Freestanding C wrapper invoking ``syscall3(SYS_GETRANDOM, ...)``, managing ``errno`` translation.

F. Ring 0 Supervisor rnginfo Command
------------------------------------

Added ``rnginfo`` (alias: ``entropy``) to ``crates/shell/src/cmds/sys.rs``:

- Default invocation displays entropy hardware source, entropy quality level and kernel subsystem integration status.
- Verbose mode (``-v``) harvests and prints a live 16-byte silicon entropy sample and queries CPUID feature flags for ``RDRAND``, ``RDSEED`` and ``RDTSC``.

4. Verification & Quality Gates
===============================

Milestone 45 was validated across all required quality gates:

1. ``make format``: 0 errors across Rust and C source trees.
2. ``make lint``: 0 errors, 0 warnings across ``clang-tidy`` and ``cargo clippy``.
3. ``make test-unit``: All host unit tests across all 12 crates passed sequentially.
4. ``make full``: 100% clean release compilation for both ``x86_64`` and ``i686`` targets.
5. Stack protector build audit: Disassembly of constructed ``x86_64`` and ``i686`` userland binaries confirms global guard checks and ``__stack_chk_fail`` calls without ``FS``/``GS``-relative canary accesses.
6. ``make test-all``: Automated headless smoke tests passed on both architectures.
7. Live QEMU Runtime Verification:

   - Userland ABI Test 34 verified ``SYS_GETRANDOM``, ``/dev/urandom`` and nonzero ``__stack_chk_guard`` initialized from ``AT_RANDOM``.
   - Network subsystem verified ICMP ping, API status fetch and file download.
   - Native ``kcc`` compiler compiled and executed a C application. ``kcc`` output is not stack-protector instrumented yet.
   - Shell pipelines and ``/dev/urandom`` verified in Ring 3.
   - Supervisor console command ``rnginfo`` and ``rnginfo -v`` verified in Ring 0.
