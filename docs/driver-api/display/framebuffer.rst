.. SPDX-License-Identifier: GPL-2.0-only

Linear Framebuffer Display Driver (VBE)
=======================================

Display Architecture
--------------------

The linear framebuffer driver in ``crates/io/src/framebuffer/lfb.rs`` provides high-resolution graphical rendering using VESA BIOS Extensions (VBE) or Multiboot2 linear framebuffer information provided by the bootloader.

Framebuffer Characteristics
---------------------------

* **Color Depth**: 32-bit true color pixels written as ``u32`` values via ``draw_pixel``, ``fill_screen`` and ``draw_rect``.
* **Direct Linear Mapping**: Writes directly to the physical framebuffer base ``FB_ADDR`` configured via ``set_resolution(width, height, pitch, addr)`` with ``FB_WIDTH``, ``FB_HEIGHT`` and ``FB_PITCH``.
* **Hardware Mouse Cursor**: Renders an 8x10 monochrome arrow cursor via ``draw_mouse_cursor(x, y)``.
* **Bitmap Font Rendering**: Draws text characters using the built-in ``FONT_8X16`` (8x16 VGA bitmap glyph table of 95 printable ASCII characters).
* **Shadow Text-Cell Console & Dirty-Cell Diffing**: The text console in ``crates/io/src/vga/console.rs`` maintains an in-RAM shadow cell grid (up to ``512x144`` cells) and a presented grid so scrolling shifts only RAM arrays with zero MMIO VRAM reads and dirty-cell blitting writes only changed glyphs via 64-bit aligned pixel-pair stores.
* **PAT Write-Combining & Batched Flush**: Physical framebuffer pages are validated via ``is_valid_framebuffer_geometry()`` (32-bpp, ``pitch >= width * 4``) and mapped with x86 ``IA32_PAT`` Write-Combining (``PA1 = 0x01``, PTE ``PAGE_WRITE_THROUGH``) in ``crates/kernel/src/init/mem.rs`` across BSP and SMP AP cores, falling back to ``0xB8000`` text mode if mapping fails; multi-byte prints, prompt drawing and synchronous Ring 0 commands use ``with_batch()`` under ``CONSOLE_LOCK``.
