.. SPDX-License-Identifier: GPL-2.0-only

Linear Framebuffer Display Driver (VBE)
=======================================

Display Architecture
--------------------

The graphical framebuffer driver in ``crates/io/src/vga/vbe.rs`` provides high-resolution graphical rendering using VESA BIOS Extensions (VBE) or Multiboot2 linear framebuffer information provided by the bootloader.

Framebuffer Characteristics
---------------------------

* **Color Depth**: 32-bit true color (8 bits red, 8 bits green, 8 bits blue, 8 bits reserved).
* **Memory Mapping**: Linear physical address mapped into kernel virtual space as uncacheable write-combining (WC) memory to maximize drawing throughput.
* **Double Buffering**: Operations render into an off-screen staging buffer and flush to the physical framebuffer during vertical refresh, preventing visual tearing and flicker.
* **Bitmap Font Rendering**: Draws text characters using built-in 8x16 VGA bitmap glyph fonts, supporting supervisor console diagnostics and splash screens.
