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
