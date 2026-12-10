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

//! Subsystem module: session.

mod vars {
    pub const BUFFER_SIZE: usize = 256;
    pub static mut INPUT_BUFFER: [u8; BUFFER_SIZE] = [0; BUFFER_SIZE];
    pub static mut BUFFER_LEN: usize = 0;
    pub static mut COMMAND_READY: bool = false;

    pub const HISTORY_SIZE: usize = 16;
    pub static mut HISTORY: [[u8; BUFFER_SIZE]; HISTORY_SIZE] = [[0; BUFFER_SIZE]; HISTORY_SIZE];
    pub static mut HISTORY_LENS: [usize; HISTORY_SIZE] = [0; HISTORY_SIZE];
    pub static mut HISTORY_COUNT: usize = 0;
    pub static mut HISTORY_INDEX: isize = -1;

    pub static mut PROMPT_COL: u16 = 0;
    pub static mut PROMPT_ROW: u16 = 0;

    pub static mut SHELL_PATH: [u8; 80] = [0u8; 80];
    pub static mut SHELL_PATH_LEN: usize = 0;

    pub static mut HOSTNAME: [u8; 32] = *b"keira                           ";
    pub static mut HOSTNAME_LEN: usize = 5;

    /// Executes a closure under interrupt-safe spinlock protection.
    pub fn with_spin_lock<F, R>(f: F) -> R
    where
        F: FnOnce() -> R,
    {
        #[cfg(all(target_os = "none", not(test)))]
        // SAFETY: Runs in Ring 0 kernel mode where `cli` is privileged and valid.
        unsafe {
            core::arch::asm!("cli");
        }
        let res = f();
        #[cfg(all(target_os = "none", not(test)))]
        // SAFETY: Runs in Ring 0 kernel mode where `sti` restores maskable interrupts.
        unsafe {
            core::arch::asm!("sti");
        }
        res
    }
}

pub use self::vars::*;
