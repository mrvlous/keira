.. SPDX-License-Identifier: GPL-2.0-only

Interrupt Service Routines (ISRs) & Exception Dispatch (i686)
=============================================================

The 32-bit Interrupt Service Routine (ISR) stubs in ``arch/x86/i686/kernel/isr.asm`` bridge hardware interrupts and CPU exceptions into Rust handlers in ``crates/arch/src/interrupts/idt.rs`` and ``crates/task/src/scheduler/dispatch.rs``.

1. Exception Stub Macros & Unified Stack Frame
==============================================

CPU exceptions (vectors ``0`` through ``31``) are generated using two NASM macros so every handler sees a uniform stack layout:

* ``exception_no_err``: Pushes a dummy ``0`` error code followed by the vector number before jumping to ``exception_common``.
* ``exception_err``: Used for exceptions where the CPU already pushes a hardware error code (``#DF``, ``#TS``, ``#NP``, ``#SS``, ``#GP``, ``#PF``, ``#AC`` and ``#CP``), pushing only the vector number.

After ``exception_common`` executes ``pushad``, the stack frame passed to ``exception_dispatcher`` is laid out as:

.. code-block:: text

   [esp + 44] = EFLAGS
   [esp + 40] = CS
   [esp + 36] = EIP
   [esp + 32] = Error Code (hardware or dummy 0)
   [esp + 28] = Exception / Interrupt Vector Number
   [esp + 0..27] = EDI, ESI, EBP, ESP, EBX, EDX, ECX, EAX (pushad)

2. Hardware IRQ & Preemption Stubs
==================================

External hardware interrupts and inter-processor interrupts (IPIs) are dispatched through dedicated assembly entry points:

* ``isr32`` (PIT / Timer IRQ 0): Invokes ``isr_handler(32)``, ``pit_handler()`` and ``schedule_tick(esp)`` to perform preemptive task switching.
* ``isr33`` (PS/2 Keyboard IRQ 1): Invokes ``isr_handler(33)`` and ``keyboard_handler()``.
* ``isr44`` (PS/2 Mouse IRQ 12): Invokes ``isr_handler(44)`` and ``mouse_handler()``.
* ``isr_tlb_shootdown`` (``VECTOR_TLB_SHOOTDOWN = 0xFD``): Invokes ``tlb_shootdown_handler()`` for SMP TLB invalidation.
* ``isr_reschedule`` (``VECTOR_RESCHEDULE = 0xFE``): Invokes ``reschedule_ipi_handler()`` for SMP scheduler wakeup.

3. Interrupt Telemetry Accounting
=================================

Every vector increments per-vector atomic hit counters in ``crates/arch/src/interrupts/idt.rs``:

* ``IRQ_HIT_COUNTERS: [AtomicUsize; 256]``: Incremented inside ``isr_handler(vector: usize)``.
* ``irq_get_counter(vector: usize) -> u64`` and ``irq_get_total() -> u64``: Expose per-vector and aggregate interrupt counts to the supervisor shell and ProcFS.
