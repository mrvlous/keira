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

//! Interrupt Descriptor Table (IDT) and hardware exception handlers.

pub mod descriptor {
    pub const VECTOR_TLB_SHOOTDOWN: usize = 0xFD;

    pub const VECTOR_RESCHEDULE: usize = 0xFE;

    #[cfg(target_arch = "x86_64")]
    #[repr(C, packed)]
    #[derive(Copy, Clone, Default)]
    pub struct IdtEntry {
        pub offset_low: u16,
        pub selector: u16,
        pub ist: u8,
        pub type_attr: u8,
        pub offset_mid: u16,
        pub offset_high: u32,
        pub zero: u32,
    }

    #[cfg(target_arch = "x86")]
    #[repr(C, packed)]
    #[derive(Copy, Clone, Default)]
    pub struct IdtEntry {
        pub offset_low: u16,
        pub selector: u16,
        pub zero: u8,
        pub type_attr: u8,
        pub offset_high: u16,
    }

    #[cfg(target_arch = "x86_64")]
    #[repr(C, packed)]
    #[derive(Copy, Clone)]
    pub struct IdtPtr {
        pub limit: u16,
        pub base: u64,
    }

    #[cfg(target_arch = "x86")]
    #[repr(C, packed)]
    #[derive(Copy, Clone)]
    pub struct IdtPtr {
        pub limit: u16,
        pub base: u32,
    }

    #[cfg(target_arch = "x86_64")]
    static mut IDT: [IdtEntry; 256] = [IdtEntry {
        offset_low: 0,
        selector: 0,
        ist: 0,
        type_attr: 0,
        offset_mid: 0,
        offset_high: 0,
        zero: 0,
    }; 256];

    #[cfg(target_arch = "x86")]
    static mut IDT: [IdtEntry; 256] = [IdtEntry {
        offset_low: 0,
        selector: 0,
        zero: 0,
        type_attr: 0,
        offset_high: 0,
    }; 256];

    static mut IDTR: IdtPtr = IdtPtr { limit: 0, base: 0 };

    extern "C" {
        fn idt_load(ptr: usize);

        fn isr32();
        fn isr33();
        fn isr44();
        fn isr_tlb_shootdown();
        fn isr_reschedule();
        fn isr_spurious();

        #[cfg(target_arch = "x86")]
        fn isr128();

        fn exception0();
        fn exception1();
        fn exception2();
        fn exception3();
        fn exception4();
        fn exception5();
        fn exception6();
        fn exception7();
        fn exception8();
        fn exception9();
        fn exception10();
        fn exception11();
        fn exception12();
        fn exception13();
        fn exception14();
        fn exception15();
        fn exception16();
        fn exception17();
        fn exception18();
        fn exception19();
        fn exception20();
        fn exception21();
        fn exception22();
        fn exception23();
        fn exception24();
        fn exception25();
        fn exception26();
        fn exception27();
        fn exception28();
        fn exception29();
        fn exception30();
        fn exception31();
    }

    pub fn set_gate(num: usize, base: usize, selector: u16, flags: u8, ist: u8) {
        if num < 256 {
            // SAFETY: `num < 256` is in bounds and IDT mutation runs with interrupts masked.
            unsafe {
                #[cfg(target_arch = "x86_64")]
                {
                    IDT[num].offset_low = (base & 0xFFFF) as u16;
                    IDT[num].selector = selector;
                    IDT[num].ist = ist;
                    IDT[num].type_attr = flags;
                    IDT[num].offset_mid = ((base >> 16) & 0xFFFF) as u16;
                    IDT[num].offset_high = ((base >> 32) & 0xFFFFFFFF) as u32;
                    IDT[num].zero = 0;
                }
                #[cfg(target_arch = "x86")]
                {
                    let _ = ist;
                    IDT[num].offset_low = (base & 0xFFFF) as u16;
                    IDT[num].selector = selector;
                    IDT[num].zero = 0;
                    IDT[num].type_attr = flags;
                    IDT[num].offset_high = ((base >> 16) & 0xFFFF) as u16;
                }
            }
        }
    }

    pub fn init() {
        // SAFETY: Runs once during single-core early boot before enabling interrupts or APs.
        unsafe {
            IDTR.limit = (core::mem::size_of::<[IdtEntry; 256]>() - 1) as u16;
            #[cfg(target_arch = "x86_64")]
            {
                IDTR.base = core::ptr::addr_of!(IDT) as u64;
            }
            #[cfg(target_arch = "x86")]
            {
                IDTR.base = core::ptr::addr_of!(IDT) as u32;
            }

            for i in 0..256 {
                set_gate(i, 0, 0, 0, 0);
            }

            let exceptions: [unsafe extern "C" fn(); 32] = [
                exception0,
                exception1,
                exception2,
                exception3,
                exception4,
                exception5,
                exception6,
                exception7,
                exception8,
                exception9,
                exception10,
                exception11,
                exception12,
                exception13,
                exception14,
                exception15,
                exception16,
                exception17,
                exception18,
                exception19,
                exception20,
                exception21,
                exception22,
                exception23,
                exception24,
                exception25,
                exception26,
                exception27,
                exception28,
                exception29,
                exception30,
                exception31,
            ];

            for (i, &handler) in exceptions.iter().enumerate() {
                set_gate(i, handler as usize, 0x08, 0x8E, 0);
            }

            // Hardware IRQ gates (Code selector 0x08, Interrupt Gate 0x8E)
            set_gate(32, isr32 as *const () as usize, 0x08, 0x8E, 0);
            set_gate(33, isr33 as *const () as usize, 0x08, 0x8E, 0);
            set_gate(44, isr44 as *const () as usize, 0x08, 0x8E, 0);

            // SMP Cross-Core TLB Shootdown IPI gate
            set_gate(
                VECTOR_TLB_SHOOTDOWN,
                isr_tlb_shootdown as *const () as usize,
                0x08,
                0x8E,
                0,
            );

            // SMP Cross-Core Reschedule IPI gate
            set_gate(
                VECTOR_RESCHEDULE,
                isr_reschedule as *const () as usize,
                0x08,
                0x8E,
                0,
            );

            // LAPIC Spurious Interrupt Vector 0xFF
            set_gate(0xFF, isr_spurious as *const () as usize, 0x08, 0x8E, 0);

            #[cfg(target_arch = "x86")]
            set_gate(128, isr128 as *const () as usize, 0x08, 0xEE, 0);

            idt_load(core::ptr::addr_of!(IDTR) as usize);
        }
    }

    /// Loads the global `IDTR` descriptor into the processor IDTR register.
    ///
    /// # Safety
    /// Caller must execute in Ring 0 (CPL 0) after `init()` has initialized `IDT` and `IDTR`
    /// and ensure no concurrent modification to `IDT` or `IDTR` occurs while loading.
    pub unsafe fn load_current_idt() {
        #[cfg(target_os = "none")]
        idt_load(core::ptr::addr_of!(IDTR) as usize);
    }
}

pub use self::descriptor::*;

pub mod handlers {
    use core::sync::atomic::{AtomicUsize, Ordering};

    use crate::interrupts::pic;

    pub static IRQ_HIT_COUNTERS: [AtomicUsize; 256] = [const { AtomicUsize::new(0) }; 256];

    pub fn irq_get_counter(vector: usize) -> u64 {
        if vector < 256 {
            IRQ_HIT_COUNTERS[vector].load(Ordering::Relaxed) as u64
        } else {
            0
        }
    }

    pub fn irq_get_total() -> u64 {
        let mut total = 0u64;
        for counter in &IRQ_HIT_COUNTERS {
            total += counter.load(Ordering::Relaxed) as u64;
        }
        total
    }

    #[no_mangle]
    pub extern "C" fn isr_handler(vector: usize) {
        if vector < 256 {
            IRQ_HIT_COUNTERS[vector].fetch_add(1, Ordering::Relaxed);
        }

        if vector == 32 {
            crate::timers::pit::pit_handler();
        } else if vector >= 40 {
            pic::send_eoi(8);
        } else {
            pic::send_eoi(0);
        }
    }
}

pub use self::handlers::*;
