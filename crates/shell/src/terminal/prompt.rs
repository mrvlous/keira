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

//! Subsystem module: prompt.

pub mod display {
    use keira_io::vga;

    use crate::state::session::{
        HOSTNAME, HOSTNAME_LEN, PROMPT_COL, PROMPT_ROW, SHELL_PATH, SHELL_PATH_LEN,
    };

    /// Print the kernel monitor shell prompt and record cursor position.
    pub fn print_prompt() {
        vga::with_batch(|| {
            // SAFETY: Runs in supervisor terminal context with exclusive access to prompt
            // cursor globals; `HOSTNAME_LEN` and `SHELL_PATH_LEN` are clamped to bounds.
            unsafe {
                vga::set_color(vga::Color::White, vga::Color::Black);
                vga::print_str("ring0@");
                let hlen = core::cmp::min(HOSTNAME_LEN, 32);
                if let Ok(hostname_str) = core::str::from_utf8(&HOSTNAME[..hlen]) {
                    vga::print_str(hostname_str);
                } else {
                    vga::print_str("keira");
                }
                vga::print_str(":");

                let plen = core::cmp::min(SHELL_PATH_LEN, 80);
                let current_path = core::str::from_utf8(&SHELL_PATH[..plen]).unwrap_or_default();

                if current_path.is_empty() {
                    vga::print_str("/");
                } else {
                    vga::print_str("/");
                    vga::print_str(current_path);
                }

                vga::print_str("# ");
                vga::set_color(vga::Color::White, vga::Color::Black);

                PROMPT_COL = vga::get_cursor_col();
                PROMPT_ROW = vga::get_cursor_row();
            }
        });
    }
}

pub use self::display::*;
pub mod logo {
    use keira_io::vga;

    /// Print the Keira ASCII boot banner and kernel version string.
    pub fn print_logo() {
        vga::set_color(vga::Color::LightGrey, vga::Color::Black);
        vga::print_str("Keira Kernel ");
        vga::print_str(env!("CARGO_PKG_VERSION"));
        #[cfg(target_arch = "x86_64")]
        vga::print_str(" (x86_64)\n\n");
        #[cfg(target_arch = "x86")]
        vga::print_str(" (i686)\n\n");
        #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
        vga::print_str("\n\n");
    }
}

pub use self::logo::*;
