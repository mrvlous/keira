.. SPDX-License-Identifier: GPL-2.0-only

Kernel Panic Containment & Diagnostic Dump
==========================================

Panic Handling Architecture
---------------------------

When an unrecoverable kernel-level invariant violation occurs within supervisor mode (Ring 0), the global panic handler in ``crates/kernel/src/diagnostic/panic.rs`` intercepts the event:

Panic Containment Workflow
--------------------------

1. **Serial COM1 Dump**: Writes ``Kernel panic - not syncing: <message>``, kernel version and source file/line location to UART COM1, terminating with ``---[ end Kernel panic - not syncing ]---``.
2. **VGA Console Output**: Displays the same formatted panic diagnostic banner in ``LightRed``/``LightGrey`` directly on the active VGA/framebuffer console.
3. **Fatal Halt Loop**: Executes ``cli`` followed by ``hlt`` in an infinite loop so the panicked core stops safely without corrupting memory or storage state.
