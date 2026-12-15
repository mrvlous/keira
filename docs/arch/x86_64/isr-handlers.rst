.. SPDX-License-Identifier: GPL-2.0-only

Interrupt Service Routines (ISRs) & IRQ Dispatch Stubs
======================================================

Low-level exception and hardware IRQ entry trampolines on ``x86_64`` are implemented in ``arch/x86/x86_64/kernel/isr.asm``, bridging CPU hardware frames to the Rust trap and IRQ handlers.

1. Unified Exception & IRQ Stack Frame
======================================

Whenever the CPU dispatches an IDT gate on ``x86_64``, hardware pushes ``SS``, ``RSP``, ``RFLAGS``, ``CS`` and ``RIP``. Vectors without a hardware error code push a synthetic ``0`` before pushing the vector number and saving all 15 general-purpose registers via ``pushaq``:

.. code-block:: text

   Unified Frame Passed to Ring 0 Handlers (136+ bytes):
   +---------------------------------------------------------------+
   | CPU Hardware Frame: SS, RSP, RFLAGS, CS, RIP                  |
   +---------------------------------------------------------------+
   | Hardware Error Code (or dummy 0 pushed by macro)              | [rsp + 128]
   +---------------------------------------------------------------+
   | Interrupt Vector Number (0..255)                              | [rsp + 120]
   +---------------------------------------------------------------+
   | Saved GPRs (RAX..R15 via pushaq / popaq)                      | [rsp + 0..119]
   +---------------------------------------------------------------+

2. SwapGS Privilege Guard Protocol
==================================

Because hardware interrupts can arrive either while running Ring 3 userland code or inside Ring 0 kernel execution, the common stubs inspect the saved ``CS`` selector privilege bits (``CS & 3``) before and after calling into Rust:

- **Ring 3 Entry (``CS & 3 != 0``)**: Executes ``swapgs`` on entry to restore the kernel per-CPU ``GS`` base and executes a matching ``swapgs`` immediately before ``iretq``.
- **Ring 0 Entry (``CS & 3 == 0``)**: Skips ``swapgs`` so active kernel per-CPU state is preserved without corruption.

3. Vector Ranges & Rust Entrypoints
===================================

* **CPU Exceptions (Vectors ``0..31``)**: Individual stubs push the error code (if omitted by hardware) and vector index, then branch to the common exception path invoking ``isr_handler``.
* **External Hardware IRQs (Vectors ``32..47`` and LAPIC vectors)**: Save full register context, invoke the Rust IRQ dispatcher for timer ticks, keyboard, mouse, serial COM1 and NIC interrupts and issue APIC/PIC End-Of-Interrupt (EOI) before restoring context via ``popaq`` and ``iretq``.
