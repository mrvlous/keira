// SPDX-License-Identifier: GPL-2.0-only
//
// Copyright (C) 2026 Moh. Ananda Firmansyah Putra
//
// This program is free software; you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation; version 2 of the License.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.

//! Linear Framebuffer (LFB) graphics driver, glyph rendering and hardware mouse cursor.

pub mod cursor {
    use super::draw::draw_pixel;

    /// Draws an 8x10 monochrome arrow cursor onto the linear framebuffer at `(x, y)`.
    ///
    /// # Safety
    /// Callers must ensure `x + 7` and `y + 9` do not overflow `u32` and satisfy the safety
    /// preconditions of [`draw_pixel`].
    pub unsafe fn draw_mouse_cursor(x: u32, y: u32) {
        let cursor_shape: [[u8; 8]; 10] = [
            [1, 0, 0, 0, 0, 0, 0, 0],
            [1, 1, 0, 0, 0, 0, 0, 0],
            [1, 2, 1, 0, 0, 0, 0, 0],
            [1, 2, 2, 1, 0, 0, 0, 0],
            [1, 2, 2, 2, 1, 0, 0, 0],
            [1, 2, 2, 2, 2, 1, 0, 0],
            [1, 2, 2, 1, 1, 0, 0, 0],
            [1, 1, 2, 1, 0, 0, 0, 0],
            [0, 0, 1, 1, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0],
        ];

        for cy in 0..10 {
            for cx in 0..8 {
                let px = x + cx;
                let py = y + cy;
                match cursor_shape[cy as usize][cx as usize] {
                    1 => draw_pixel(px, py, 0x000000),
                    2 => draw_pixel(px, py, 0xFFFFFF),
                    _ => {}
                }
            }
        }
    }
}

pub mod draw {
    use super::state::{FB_ADDR, FB_HEIGHT, FB_PITCH, FB_WIDTH};

    /// Writes a 32-bit pixel color at `(x, y)` in the linear framebuffer.
    ///
    /// # Safety
    /// When `x < FB_WIDTH` and `y < FB_HEIGHT`, `FB_ADDR` must point to a valid writable
    /// 4-byte-aligned 32-bpp framebuffer covering `FB_HEIGHT` rows of `FB_PITCH` bytes.
    /// Callers must ensure `y * (FB_PITCH / 4) + x` does not overflow `u32` and synchronize
    /// access to the `FB_*` statics.
    pub unsafe fn draw_pixel(x: u32, y: u32, color: u32) {
        if x >= FB_WIDTH || y >= FB_HEIGHT {
            return;
        }
        let offset = (y * (FB_PITCH / 4) + x) as usize;
        let ptr = FB_ADDR as *mut u32;
        *ptr.add(offset) = color;
    }

    /// Fills the entire linear framebuffer with a solid 32-bit color.
    ///
    /// # Safety
    /// `FB_ADDR` must point to a valid writable 4-byte-aligned 32-bpp framebuffer covering
    /// `FB_HEIGHT` rows of `FB_PITCH` bytes and callers must synchronize concurrent access to
    /// `FB_*`.
    pub unsafe fn fill_screen(color: u32) {
        for y in 0..FB_HEIGHT {
            for x in 0..FB_WIDTH {
                draw_pixel(x, y, color);
            }
        }
    }

    /// Draws a filled rectangle at `(x, y)` with dimensions `w` by `h`.
    ///
    /// # Safety
    /// Callers must ensure `x + w` and `y + h` do not overflow `u32` and satisfy the safety
    /// preconditions of [`draw_pixel`].
    pub unsafe fn draw_rect(x: u32, y: u32, w: u32, h: u32, color: u32) {
        for py in y..(y + h) {
            for px in x..(x + w) {
                draw_pixel(px, py, color);
            }
        }
    }
}

pub mod driver {
    use super::state::{FB_ACTIVE, FB_ADDR, FB_HEIGHT, FB_PITCH, FB_WIDTH};

    /// Configures the global linear framebuffer geometry and base address.
    ///
    /// # Safety
    /// Callers must ensure exclusive access to the `FB_*` statics during update and when
    /// `addr` is non-zero must ensure `addr` is a valid writable 4-byte-aligned framebuffer
    /// base covering `height` rows of `pitch` bytes.
    pub unsafe fn set_resolution(width: u32, height: u32, pitch: u32, addr: u64) {
        FB_WIDTH = width;
        FB_HEIGHT = height;
        FB_PITCH = pitch;
        if addr != 0 {
            FB_ADDR = addr;
            FB_ACTIVE = true;
        }
    }
}

pub mod font {
    use super::draw::draw_pixel;

    pub const FONT_8X16: [[u8; 16]; 95] = [
        [0; 16],
        [0, 0, 0, 24, 24, 24, 24, 24, 24, 0, 24, 24, 0, 0, 0, 0],
        [0, 0, 102, 102, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 36, 36, 126, 36, 36, 126, 36, 36, 0, 0, 0, 0, 0, 0],
        [0, 0, 24, 60, 102, 24, 60, 96, 60, 24, 102, 60, 24, 0, 0, 0],
        [0, 0, 0, 99, 102, 12, 24, 48, 102, 198, 0, 0, 0, 0, 0, 0],
        [0, 0, 56, 108, 108, 56, 122, 102, 102, 110, 0, 0, 0, 0, 0, 0],
        [0, 0, 24, 24, 48, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 12, 24, 48, 48, 48, 48, 24, 12, 0, 0, 0, 0, 0, 0],
        [0, 0, 48, 24, 12, 12, 12, 12, 24, 48, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 102, 60, 255, 60, 102, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 24, 24, 126, 24, 24, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 24, 24, 48, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 126, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 24, 24, 0, 0, 0, 0, 0, 0],
        [0, 0, 3, 6, 12, 24, 48, 96, 192, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 110, 118, 102, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 24, 56, 24, 24, 24, 24, 126, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 6, 12, 24, 48, 126, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 6, 28, 6, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 12, 28, 60, 108, 126, 12, 12, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 126, 96, 124, 6, 6, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 96, 124, 102, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 126, 6, 12, 24, 48, 48, 48, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 102, 60, 102, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 102, 62, 6, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 24, 24, 0, 0, 24, 24, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 24, 24, 0, 0, 24, 24, 48, 0, 0, 0, 0, 0, 0],
        [0, 0, 12, 24, 48, 96, 48, 24, 12, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 126, 0, 126, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 48, 24, 12, 6, 12, 24, 48, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 6, 12, 24, 0, 24, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 110, 110, 96, 60, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 24, 60, 102, 102, 126, 102, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 124, 102, 102, 124, 102, 102, 124, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 96, 96, 96, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 120, 108, 102, 102, 102, 108, 120, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 126, 96, 96, 120, 96, 96, 126, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 126, 96, 96, 120, 96, 96, 96, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 96, 110, 102, 102, 62, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 102, 102, 102, 126, 102, 102, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 24, 24, 24, 24, 24, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 30, 12, 12, 12, 12, 108, 56, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 102, 108, 120, 112, 120, 108, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 96, 96, 96, 96, 96, 96, 126, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 99, 119, 127, 107, 99, 99, 99, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 102, 118, 126, 110, 102, 102, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 102, 102, 102, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 124, 102, 102, 124, 96, 96, 96, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 102, 102, 102, 108, 60, 12, 0, 0, 0, 0, 0, 0],
        [0, 0, 124, 102, 102, 124, 108, 102, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 60, 102, 96, 60, 6, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 126, 24, 24, 24, 24, 24, 24, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 102, 102, 102, 102, 102, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 102, 102, 102, 102, 102, 60, 24, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 99, 99, 99, 107, 127, 119, 99, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 102, 102, 60, 24, 60, 102, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 102, 102, 102, 60, 24, 24, 24, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 126, 6, 12, 24, 48, 96, 126, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 30, 24, 24, 24, 24, 24, 30, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 192, 96, 48, 24, 12, 6, 3, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 120, 24, 24, 24, 24, 24, 120, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 24, 60, 102, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0],
        [0, 0, 48, 24, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 60, 6, 62, 102, 62, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 96, 96, 124, 102, 102, 102, 124, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 60, 102, 96, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 6, 6, 62, 102, 102, 102, 62, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 60, 102, 126, 96, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 28, 54, 48, 120, 48, 48, 48, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 62, 102, 102, 62, 6, 102, 60, 0, 0, 0, 0, 0],
        [0, 0, 96, 96, 124, 102, 102, 102, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 24, 0, 56, 24, 24, 24, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 12, 0, 28, 12, 12, 12, 12, 108, 56, 0, 0, 0, 0, 0],
        [0, 0, 96, 96, 102, 108, 120, 108, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 56, 24, 24, 24, 24, 24, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 102, 127, 127, 107, 99, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 124, 102, 102, 102, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 60, 102, 102, 102, 60, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 124, 102, 102, 124, 96, 96, 96, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 62, 102, 102, 62, 6, 6, 6, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 124, 102, 96, 96, 96, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 62, 96, 60, 6, 124, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 48, 48, 126, 48, 48, 54, 28, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 102, 102, 102, 102, 62, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 102, 102, 102, 60, 24, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 99, 107, 127, 62, 34, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 102, 60, 24, 60, 102, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 102, 102, 102, 62, 6, 102, 60, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 126, 12, 24, 48, 126, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 14, 24, 24, 112, 24, 24, 14, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 24, 24, 24, 0, 24, 24, 24, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 112, 24, 24, 14, 24, 24, 112, 0, 0, 0, 0, 0, 0, 0],
        [0, 0, 118, 220, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    ];

    /// Renders a printable ASCII 8x16 glyph at pixel coordinates `(x, y)`.
    ///
    /// # Safety
    /// Callers must ensure `x + 7` and `y + 15` do not overflow `u32` and satisfy the safety
    /// preconditions of [`draw_pixel`].
    pub unsafe fn draw_char(x: u32, y: u32, c: char, fg: u32, bg: u32) {
        let ascii = c as usize;
        if !(32..=126).contains(&ascii) {
            return;
        }
        let font_idx = ascii - 32;
        let glyph = FONT_8X16[font_idx];

        for (row, &bitmask) in glyph.iter().enumerate() {
            for col in 0..8 {
                if (bitmask & (1 << (7 - col))) != 0 {
                    draw_pixel(x + col, y + (row as u32), fg);
                } else if bg != 0xFF000000 {
                    draw_pixel(x + col, y + (row as u32), bg);
                }
            }
        }
    }

    /// Renders a string of 8x16 glyphs starting at pixel coordinates `(x, y)`.
    ///
    /// # Safety
    /// Callers must ensure advancing `cur_x` by 8 per character and adding 7 in [`draw_char`]
    /// does not overflow `u32` and satisfy the safety preconditions of [`draw_char`].
    pub unsafe fn draw_string(x: u32, y: u32, text: &str, fg: u32, bg: u32) {
        let mut cur_x = x;
        for c in text.chars() {
            if c == '\n' {
                cur_x = x;
                continue;
            }
            draw_char(cur_x, y, c, fg, bg);
            cur_x += 8;
        }
    }
}

pub mod state {
    pub static mut FB_ADDR: u64 = 0xFD000000;

    pub static mut FB_WIDTH: u32 = 1024;

    pub static mut FB_HEIGHT: u32 = 768;

    pub static mut FB_PITCH: u32 = 4096;

    pub static mut FB_BPP: u8 = 32;

    pub static mut FB_ACTIVE: bool = false;
}

pub use self::cursor::*;
pub use self::draw::*;
pub use self::driver::*;
pub use self::font::*;
pub use self::state::*;

#[cfg(test)]
mod tests {
    use super::font::FONT_8X16;

    #[test]
    fn test_font_8x16_geometry() {
        assert_eq!(FONT_8X16.len(), 95);
        for glyph in FONT_8X16.iter() {
            assert_eq!(glyph.len(), 16);
        }
    }

    #[test]
    fn test_resolution_invariants() {
        // SAFETY: Test only reads `FB_*` geometry fields without dereferencing VRAM and assumes
        // single-threaded access to framebuffer statics.
        unsafe {
            super::driver::set_resolution(1920, 1080, 1920 * 4, 0x1_0000_0000);
            let width = *core::ptr::addr_of!(super::state::FB_WIDTH);
            let height = *core::ptr::addr_of!(super::state::FB_HEIGHT);
            let pitch = *core::ptr::addr_of!(super::state::FB_PITCH);
            let addr = *core::ptr::addr_of!(super::state::FB_ADDR);

            assert_eq!(width, 1920);
            assert_eq!(height, 1080);
            assert_eq!(pitch, 7680);
            assert_eq!(addr, 0x1_0000_0000);
            assert!(super::state::FB_ACTIVE);

            // Reset to default
            super::driver::set_resolution(1024, 768, 4096, 0xFD000000);
        }
    }
}
