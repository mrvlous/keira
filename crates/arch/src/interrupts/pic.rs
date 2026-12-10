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

//! Dual 8259 Programmable Interrupt Controller (PIC) driver in pure Rust.
//!
//! Provides cascade initialization, vector remapping, masking and End-of-Interrupt (EOI) signaling.

use crate::cpu::{inb, io_wait, outb};

/// Master PIC Command/Status I/O Port.
pub const PIC1_COMMAND: u16 = 0x20;
/// Master PIC Data/Mask I/O Port.
pub const PIC1_DATA: u16 = 0x21;
/// Slave PIC Command/Status I/O Port.
pub const PIC2_COMMAND: u16 = 0xA0;
/// Slave PIC Data/Mask I/O Port.
pub const PIC2_DATA: u16 = 0xA1;

const ICW1_ICW4: u8 = 0x01;
const ICW1_INIT: u8 = 0x10;
const ICW4_8086: u8 = 0x01;
const PIC_EOI: u8 = 0x20;

/// Executes the cascade initialization sequence on the 8259 PIC pair.
///
/// # Arguments
///
/// * `offset1` - IRQ base vector offset for Master PIC (typically 32).
/// * `offset2` - IRQ base vector offset for Slave PIC (typically 40).
pub fn init(offset1: u8, offset2: u8) {
    // SAFETY: Runs in Ring 0 during single-core boot to program standard 8259 PIC I/O ports.
    unsafe {
        // ICW1: Start initialization in cascade mode
        outb(PIC1_COMMAND, ICW1_INIT | ICW1_ICW4);
        io_wait();
        outb(PIC2_COMMAND, ICW1_INIT | ICW1_ICW4);
        io_wait();

        // ICW2: Vector offset
        outb(PIC1_DATA, offset1);
        io_wait();
        outb(PIC2_DATA, offset2);
        io_wait();

        // ICW3: Cascade wiring (Master: slave at IRQ2 / bit 2 = 4; Slave: cascade identity 2)
        outb(PIC1_DATA, 4);
        io_wait();
        outb(PIC2_DATA, 2);
        io_wait();

        // ICW4: 8086/88 mode
        outb(PIC1_DATA, ICW4_8086);
        io_wait();
        outb(PIC2_DATA, ICW4_8086);
        io_wait();

        // Mask all interrupts initially
        outb(PIC1_DATA, 0xFF);
        outb(PIC2_DATA, 0xFF);

        // Unmask IRQ2 (slave PIC line on master PIC)
        clear_mask(2);
    }
}

/// Signals End-of-Interrupt (EOI) command byte to hardware PIC controller.
pub fn send_eoi(irq: u8) {
    // SAFETY: Runs in Ring 0 inside an interrupt handler for remapped 8259 PIC ports.
    unsafe {
        if irq >= 8 {
            outb(PIC2_COMMAND, PIC_EOI);
        }
        outb(PIC1_COMMAND, PIC_EOI);
    }
}

/// Sets mask bit to disable interrupt signal on target IRQ line.
pub fn set_mask(mut irq: u8) {
    // SAFETY: Ring 0 port I/O to 8259 PIC data registers using a masked `0..7` bit shift.
    unsafe {
        let port = if irq < 8 {
            PIC1_DATA
        } else {
            irq -= 8;
            PIC2_DATA
        };
        let value = inb(port) | (1 << irq);
        outb(port, value);
    }
}

/// Clears mask bit to enable interrupt signal on target IRQ line.
pub fn clear_mask(mut irq: u8) {
    // SAFETY: Ring 0 port I/O to 8259 PIC data registers using a masked `0..7` bit shift.
    unsafe {
        let port = if irq < 8 {
            PIC1_DATA
        } else {
            irq -= 8;
            PIC2_DATA
        };
        let value = inb(port) & !(1 << irq);
        outb(port, value);
    }
}

#[no_mangle]
pub extern "C" fn pic_eoi(irq: u8) {
    send_eoi(irq);
}

#[no_mangle]
pub extern "C" fn pic_clear_mask(irq: u8) {
    clear_mask(irq);
}

#[no_mangle]
pub extern "C" fn pic_set_mask(irq: u8) {
    set_mask(irq);
}

pub mod i8259 {
    pub use super::*;
}
