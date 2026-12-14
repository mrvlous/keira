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

//! VGA color attributes and RGB conversions.

pub mod types {
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    #[repr(u8)]
    pub enum Color {
        Black = 0,
        Blue = 1,
        Green = 2,
        Cyan = 3,
        Red = 4,
        Magenta = 5,
        Brown = 6,
        LightGrey = 7,
        DarkGrey = 8,
        LightBlue = 9,
        LightGreen = 10,
        LightCyan = 11,
        LightRed = 12,
        LightMagenta = 13,
        Yellow = 14,
        White = 15,
    }

    pub const PALETTE_RGB: [u32; 16] = [
        0x000000, // Black
        0x0000AA, // Blue
        0x00AA00, // Green
        0x00AAAA, // Cyan
        0xAA0000, // Red
        0xAA00AA, // Magenta
        0xAA5500, // Brown
        0xAAAAAA, // LightGrey
        0x555555, // DarkGrey
        0x5555FF, // LightBlue
        0x55FF55, // LightGreen
        0x55FFFF, // LightCyan
        0xFF5555, // LightRed
        0xFF55FF, // LightMagenta
        0xFFFF55, // Yellow
        0xFFFFFF, // White
    ];

    impl Color {
        /// Converts a VGA 16-color palette index to 32-bpp RGB integer representation.
        pub const fn to_rgb(self) -> u32 {
            PALETTE_RGB[self as usize]
        }
    }
}

pub use self::types::*;
