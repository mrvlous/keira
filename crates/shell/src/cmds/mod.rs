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

//! Categorized modular shell command handlers for the Keira Kernel.

pub mod dev;
pub mod fs;
pub mod proc;
pub mod sys;
pub mod util;

#[cfg(test)]
mod tests;

pub use dev::*;
pub use fs::*;
pub use proc::*;
pub use sys::*;
pub use util::*;

pub(crate) mod fmt {
    use keira_io::vga;

    /// Prints `s` followed by trailing spaces until `width` columns are filled.
    pub(crate) fn print_str_padded(s: &str, width: usize) {
        vga::print_str(s);
        for _ in s.len()..width {
            vga::print_str(" ");
        }
    }

    /// Prints a key-value diagnostic line `  <label>  : <val> [suffix]\n`.
    pub(crate) fn print_label_u64(label: &str, val: u64, suffix: &str) {
        vga::set_color(vga::Color::LightGrey, vga::Color::Black);
        vga::print_str("  ");
        vga::print_str(label);
        for _ in 0..30usize.saturating_sub(label.len()) {
            vga::print_str(" ");
        }
        vga::print_str(": ");
        vga::set_color(vga::Color::White, vga::Color::Black);
        vga::print_u64(val);
        if !suffix.is_empty() {
            vga::print_str(" ");
            vga::print_str(suffix);
        }
        vga::print_str("\n");
    }
}
