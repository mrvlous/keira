.. SPDX-License-Identifier: GPL-2.0-only

VGA 80x25 Monochrome & Color Text Driver
========================================

Hardware Console Architecture
-----------------------------

The VGA text console driver in ``crates/io/src/vga/`` provides primary diagnostic display output for early boot messages, kernel panics and the supervisor emergency console.

Hardware Memory Mapping
-----------------------

* **Text Framebuffer Address**: Physical memory at ``0x000B8000``, mapped into kernel space.
* **Dimensions**: 80 columns by 25 rows (2000 character cells total, 4000 bytes memory).
* **Character Cell Structure**: Each 16-bit word consists of an 8-bit ASCII character code (low byte) and an 8-bit attribute byte (high byte) defining 4-bit foreground color and 4-bit background color.

Hardware Cursor Manipulation
----------------------------

The hardware blinking cursor is controlled via the CRT Controller (CRTC) index register (I/O Port ``0x3D4``) and data register (I/O Port ``0x3D5``):

* Register ``0x0E``: Cursor Location High byte.
* Register ``0x0F``: Cursor Location Low byte.

Shadow Scrolling & Batched Updates
----------------------------------

* Text-mode output shares the unified in-RAM shadow text-cell grid with dirty-row tracking so scrolling avoids reading ``0x000B8000`` MMIO memory.
* Hardware CRTC cursor updates and modified cell writes flush once per ``print()`` or ``with_batch()`` region under ``CONSOLE_LOCK``.

Kernel Log Console Gating
--------------------------

``kernel_log_sink()`` renders each structured kernel log record to VGA and COM1 while ``KERNEL_LOG_CONSOLE`` is enabled:

* ``KERNEL_LOG_CONSOLE`` is enabled during early boot so boot progress is rendered on both sinks. After printing the kernel banner, ``enter_main_loop()`` calls ``disable_kernel_log_console()``; post-boot ``KERN_NOTICE``, ``KERN_INFO`` and ``KERN_DEBUG`` records are then written only to the 32 KiB system log ring buffer (readable through ``dmesg`` and supervisor ``syslog``), while ``KERN_WARNING`` and higher-severity records stay visible on VGA and COM1.
* COM1 receives only structured kernel log records; VGA remains the interactive console for the supervisor shell and Ring 3 ``stdout``/``stderr`` output.

Text-Mode Mouse Pointer
-----------------------

When the linear framebuffer is unavailable, the pointing device is rendered as a single highlighted cell in the shadow text grid:

* ``vga_draw_mouse_text(x, y)`` saves the underlying character and attribute cell, then overlays it with a foreground/background-swapped blank cell and flushes the affected row.
* ``vga_clear_mouse_text(x, y)`` restores the saved cell only if the coordinates still match the active pointer overlay, so stale cleanup cannot overwrite newer console output.
* Both helpers run under ``CONSOLE_LOCK`` through the ``vga_draw_mouse`` and ``vga_clear_mouse`` wrappers.
