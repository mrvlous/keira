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

//! PS/2 Mouse driver and packet parser.

pub mod driver {
    use super::packet::{
        MOUSE_CMD_ENABLE_STREAM, MOUSE_CMD_SET_DEFAULTS, MOUSE_FLAGS_SYNC, MOUSE_FLAGS_X_OVERFLOW,
        MOUSE_FLAGS_Y_OVERFLOW, MOUSE_IRQ, PS2_CMD_ENABLE_MOUSE, PS2_CMD_READ_CONFIG,
        PS2_CMD_WRITE_CONFIG, PS2_CMD_WRITE_MOUSE, PS2_STATUS_INPUT_FULL, PS2_STATUS_MOUSE_DATA,
        PS2_STATUS_OUTPUT_FULL,
    };
    use crate::vga::console::{vga_clear_mouse, vga_draw_mouse};
    use keira_arch::cpu::{inb, outb};
    use keira_arch::interrupts::pic;

    pub const PS2_DATA_PORT: u16 = 0x60;

    pub const PS2_STATUS_PORT: u16 = 0x64;

    pub const PS2_COMMAND_PORT: u16 = 0x64;

    static mut MOUSE_CYCLE: u8 = 0;
    static mut MOUSE_BYTE: [i8; 3] = [0; 3];

    pub static mut MOUSE_X: i32 = 40;

    pub static mut MOUSE_Y: i32 = 12;

    static mut MOUSE_FX: i32 = 40 * 256;
    static mut MOUSE_FY: i32 = 12 * 256;

    pub static mut MOUSE_MAX_X: i32 = 80;

    pub static mut MOUSE_MAX_Y: i32 = 25;

    pub static mut MOUSE_SENSITIVITY_X: i32 = 24;

    pub static mut MOUSE_SENSITIVITY_Y: i32 = 12;

    pub fn set_resolution(width: i32, height: i32) {
        // SAFETY: Serialized Ring 0 setup updates mouse resolution and sensitivity statics.
        unsafe {
            MOUSE_MAX_X = width;
            MOUSE_MAX_Y = height;
            MOUSE_X = width / 2;
            MOUSE_Y = height / 2;
            MOUSE_FX = MOUSE_X * 256;
            MOUSE_FY = MOUSE_Y * 256;

            if width > 80 {
                MOUSE_SENSITIVITY_X = 512;
                MOUSE_SENSITIVITY_Y = 512;
            } else {
                MOUSE_SENSITIVITY_X = 24;
                MOUSE_SENSITIVITY_Y = 12;
            }
        }
    }

    fn mouse_wait(a_type: u8) {
        let mut timeout: u32 = 100_000;
        // SAFETY: Ring 0 read of PS/2 controller status port 0x64 within a bounded poll loop.
        unsafe {
            if a_type == 0 {
                while timeout > 0 {
                    timeout -= 1;
                    if (inb(PS2_STATUS_PORT) & PS2_STATUS_OUTPUT_FULL) == PS2_STATUS_OUTPUT_FULL {
                        return;
                    }
                }
            } else {
                while timeout > 0 {
                    timeout -= 1;
                    if (inb(PS2_STATUS_PORT) & PS2_STATUS_INPUT_FULL) == 0 {
                        return;
                    }
                }
            }
        }
    }

    fn mouse_write(cmd: u8) {
        mouse_wait(1);
        // SAFETY: Ring 0 write of auxiliary-device prefix 0xD4 to port 0x64 after input-ready poll.
        unsafe {
            outb(PS2_COMMAND_PORT, PS2_CMD_WRITE_MOUSE);
        }
        mouse_wait(1);
        // SAFETY: Ring 0 write of mouse command byte to data port 0x60 after input-ready poll.
        unsafe {
            outb(PS2_DATA_PORT, cmd);
        }
    }

    fn mouse_read() -> u8 {
        mouse_wait(0);
        // SAFETY: Ring 0 read from PS/2 data port 0x60 after polling output-buffer readiness.
        unsafe { inb(PS2_DATA_PORT) }
    }

    pub fn init() {
        mouse_wait(1);
        // SAFETY: Ring 0 PS/2 init writes enable-mouse command 0xA8 to port 0x64 after wait.
        unsafe {
            outb(PS2_COMMAND_PORT, PS2_CMD_ENABLE_MOUSE);
        }

        mouse_wait(1);
        // SAFETY: Ring 0 PS/2 init writes read-config command 0x20 to port 0x64 after wait.
        unsafe {
            outb(PS2_COMMAND_PORT, PS2_CMD_READ_CONFIG);
        }
        mouse_wait(0);
        // SAFETY: Ring 0 PS/2 init reads controller config byte from port 0x60 after wait.
        let mut status = unsafe { inb(PS2_DATA_PORT) };

        status |= 2;
        status &= !0x20;

        mouse_wait(1);
        // SAFETY: Ring 0 PS/2 init writes write-config command 0x60 to port 0x64 after wait.
        unsafe {
            outb(PS2_COMMAND_PORT, PS2_CMD_WRITE_CONFIG);
        }
        mouse_wait(1);
        // SAFETY: Ring 0 PS/2 init writes updated config byte to port 0x60 after wait.
        unsafe {
            outb(PS2_DATA_PORT, status);
        }

        mouse_write(MOUSE_CMD_SET_DEFAULTS);
        let _ = mouse_read();

        mouse_write(MOUSE_CMD_ENABLE_STREAM);
        let _ = mouse_read();

        pic::clear_mask(MOUSE_IRQ);

        // SAFETY: Serialized PS/2 init reads `MOUSE_X` and `MOUSE_Y` with no concurrent mutations.
        unsafe {
            vga_draw_mouse(MOUSE_X as u16, MOUSE_Y as u16);
        }
    }

    #[no_mangle]
    pub extern "C" fn mouse_handler() {
        // SAFETY: Ring 0 IRQ12 handler context reads ports 0x64/0x60 and updates mouse state.
        unsafe {
            let status = inb(PS2_STATUS_PORT);

            if (status & PS2_STATUS_MOUSE_DATA) == PS2_STATUS_MOUSE_DATA
                && (status & PS2_STATUS_OUTPUT_FULL) == PS2_STATUS_OUTPUT_FULL
            {
                let byte = inb(PS2_DATA_PORT) as i8;
                MOUSE_BYTE[MOUSE_CYCLE as usize] = byte;
                MOUSE_CYCLE += 1;

                if MOUSE_CYCLE == 1 && ((MOUSE_BYTE[0] as u8) & MOUSE_FLAGS_SYNC) == 0 {
                    MOUSE_CYCLE = 0;
                    pic::send_eoi(MOUSE_IRQ);
                    return;
                }

                if MOUSE_CYCLE == 3 {
                    MOUSE_CYCLE = 0;

                    let flags = MOUSE_BYTE[0] as u8;
                    if (flags & (MOUSE_FLAGS_X_OVERFLOW | MOUSE_FLAGS_Y_OVERFLOW)) == 0 {
                        MOUSE_FX += (MOUSE_BYTE[1] as i32) * MOUSE_SENSITIVITY_X;
                        MOUSE_FY -= (MOUSE_BYTE[2] as i32) * MOUSE_SENSITIVITY_Y;

                        if MOUSE_FX < 0 {
                            MOUSE_FX = 0;
                        }
                        if MOUSE_FX >= MOUSE_MAX_X * 256 {
                            MOUSE_FX = (MOUSE_MAX_X - 1) * 256;
                        }
                        if MOUSE_FY < 0 {
                            MOUSE_FY = 0;
                        }
                        if MOUSE_FY >= MOUSE_MAX_Y * 256 {
                            MOUSE_FY = (MOUSE_MAX_Y - 1) * 256;
                        }

                        let new_x = MOUSE_FX / 256;
                        let new_y = MOUSE_FY / 256;

                        if new_x != MOUSE_X || new_y != MOUSE_Y {
                            vga_clear_mouse(MOUSE_X as u16, MOUSE_Y as u16);
                            MOUSE_X = new_x;
                            MOUSE_Y = new_y;
                            vga_draw_mouse(MOUSE_X as u16, MOUSE_Y as u16);
                        }
                    }
                }
            } else if (status & PS2_STATUS_OUTPUT_FULL) != 0 {
                inb(PS2_DATA_PORT);
            }

            pic::send_eoi(MOUSE_IRQ);
        }
    }

    #[no_mangle]
    pub extern "C" fn mouse_set_resolution(width: i32, height: i32) {
        set_resolution(width, height);
    }
}

pub mod packet {
    pub const PS2_STATUS_OUTPUT_FULL: u8 = 0x01;

    pub const PS2_STATUS_INPUT_FULL: u8 = 0x02;

    pub const PS2_STATUS_MOUSE_DATA: u8 = 0x20;

    pub const PS2_CMD_READ_CONFIG: u8 = 0x20;

    pub const PS2_CMD_WRITE_CONFIG: u8 = 0x60;

    pub const PS2_CMD_ENABLE_MOUSE: u8 = 0xA8;

    pub const PS2_CMD_WRITE_MOUSE: u8 = 0xD4;

    pub const MOUSE_CMD_SET_DEFAULTS: u8 = 0xF6;

    pub const MOUSE_CMD_ENABLE_STREAM: u8 = 0xF4;

    pub const MOUSE_FLAGS_SYNC: u8 = 0x08;

    pub const MOUSE_FLAGS_X_OVERFLOW: u8 = 0x40;

    pub const MOUSE_FLAGS_Y_OVERFLOW: u8 = 0x80;

    pub const MOUSE_IRQ: u8 = 12;
}

pub use self::driver::*;
pub use self::packet::*;

#[cfg(test)]
mod tests {
    use super::driver::{set_resolution, MOUSE_MAX_X, MOUSE_MAX_Y, MOUSE_X, MOUSE_Y};

    #[test]
    fn test_mouse_resolution_setting() {
        set_resolution(1024, 768);
        // SAFETY: Reads mouse coordinate statics after `set_resolution(1024, 768)` without writers.
        unsafe {
            let max_x = *core::ptr::addr_of!(MOUSE_MAX_X);
            let max_y = *core::ptr::addr_of!(MOUSE_MAX_Y);
            let x = *core::ptr::addr_of!(MOUSE_X);
            let y = *core::ptr::addr_of!(MOUSE_Y);
            assert_eq!(max_x, 1024);
            assert_eq!(max_y, 768);
            assert_eq!(x, 512);
            assert_eq!(y, 384);
        }

        set_resolution(80, 25);
        // SAFETY: Reads mouse coordinate statics after `set_resolution(80, 25)` without writers.
        unsafe {
            let max_x = *core::ptr::addr_of!(MOUSE_MAX_X);
            let max_y = *core::ptr::addr_of!(MOUSE_MAX_Y);
            let x = *core::ptr::addr_of!(MOUSE_X);
            let y = *core::ptr::addr_of!(MOUSE_Y);
            assert_eq!(max_x, 80);
            assert_eq!(max_y, 25);
            assert_eq!(x, 40);
            assert_eq!(y, 12);
        }
    }
}
