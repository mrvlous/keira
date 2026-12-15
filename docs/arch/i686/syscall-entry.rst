.. SPDX-License-Identifier: GPL-2.0-only

Syscall Router & Entry Routing
==============================

System call invocations on 32-bit Keira use software interrupt vector ``0x80`` implemented in ``arch/x86/i686/kernel/syscall.asm``.

1. Register Calling Conventions
===============================

Conforming to traditional 32-bit Linux syscall ABI:

.. list-table:: 32-bit Syscall Register Mapping
   :widths: 25 75
   :header-rows: 1

   * - Register
     - Content / Meaning
   * - ``EAX``
     - Syscall Vector Number (1 - 114 and Linux-compat aliases)
   * - ``EBX``
     - First argument
   * - ``ECX``
     - Second argument
   * - ``EDX``
     - Third argument
   * - ``ESI``
     - Fourth argument
   * - ``EDI``
     - Fifth argument
   * - ``EBP``
     - Sixth argument

Return codes are placed back into ``EAX`` before returning via ``iret``.

2. Subsystem Handler Routing
============================

``syscall_dispatcher`` in ``crates/syscall/src/dispatcher/router.rs`` routes the syscall number to modular subsystem handlers under ``crates/syscall/src/dispatcher/handlers/``:

* Filesystem handlers (``fs.rs``)
* Process handlers (``process.rs``)
* Memory management handlers (``memory.rs``)
* Networking handlers (``net.rs``)
* Multiplexing handlers (``poll.rs`` and ``select.rs``)
* IPC, signal, resource and system handlers (``ipc.rs``, ``signal.rs``, ``resource.rs`` and ``system.rs``)
