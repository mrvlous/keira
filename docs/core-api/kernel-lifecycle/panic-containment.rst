.. SPDX-License-Identifier: GPL-2.0-only

Kernel Panic Containment & Diagnostic Dump
==========================================

Panic Handling Architecture
---------------------------

When an unrecoverable kernel-level invariant violation or hardware fault occurs within supervisor mode (Ring 0), the global panic handler in ``crates/core/src/`` intercepts the event:

Panic Containment Workflow
--------------------------

1. **Interrupt Masking**: Immediately executes ``cli`` to disable local CPU interrupts, preventing reentrant interrupts from corrupting stack traces.
2. **SMP Core Interruption**: Broadcasts Non-Maskable Interrupts (NMI) or halt IPIs to all secondary Application Processors, halting their execution pipelines safely.
3. **Hardware Frame Dumping**: Prints complete CPU register state, current core ID, active task PID and stack frames across both serial UART COM1 and VGA video displays.
4. **Emergency Shell Fallback**: In non-catastrophic failures, yields control to the supervisor emergency console, allowing administrators to inspect memory and reboot cleanly.
