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

//! Physical memory manager synchronization lock and debug assertions.

pub mod guard {
    #[cfg(debug_assertions)]
    use core::sync::atomic::AtomicIsize;
    use core::sync::atomic::{AtomicBool, Ordering};

    pub(crate) static PMM_LOCK: AtomicBool = AtomicBool::new(false);
    #[cfg(debug_assertions)]
    pub(crate) static PMM_HOLDER_CORE: AtomicIsize = AtomicIsize::new(-1);

    #[cfg(test)]
    thread_local! {
        pub(crate) static CURRENT_THREAD_HOLDS_PMM: core::cell::Cell<bool> = const { core::cell::Cell::new(false) };
        pub(crate) static TEST_CPU_ID: core::cell::Cell<Option<isize>> = const { core::cell::Cell::new(None) };
    }

    #[cfg(test)]
    pub fn set_test_cpu_id(cpu_id: isize) {
        TEST_CPU_ID.with(|c| c.set(Some(cpu_id)));
    }

    #[cfg(test)]
    pub fn clear_test_cpu_id() {
        TEST_CPU_ID.with(|c| c.set(None));
    }

    #[inline(always)]
    pub fn get_current_cpu_id() -> isize {
        #[cfg(target_os = "none")]
        {
            // SAFETY: Bare-metal kernel runs with Local APIC MMIO mapped and enabled.
            unsafe { keira_arch::interrupts::get_current_lapic_id() as isize }
        }
        #[cfg(all(not(target_os = "none"), test))]
        {
            TEST_CPU_ID.with(|c| c.get().unwrap_or(0))
        }
        #[cfg(all(not(target_os = "none"), not(test)))]
        {
            0
        }
    }

    pub struct PmmGuard {
        pub irq_state: bool,
    }

    impl PmmGuard {
        /// Acquires the global physical memory allocator spinlock.
        ///
        /// Disables interrupts on bare metal targets and records the current CPU core
        /// to detect accidental recursive acquisitions.
        pub fn lock() -> Self {
            #[cfg(target_os = "none")]
            let irq_state = {
                // SAFETY: Kernel runs in Ring 0 with a valid stack; `cli()` clears IF if set.
                unsafe {
                    let rflags = keira_arch::cpu::read_rflags();
                    let enabled = (rflags & 0x200) != 0;
                    if enabled {
                        keira_arch::cpu::cli();
                    }
                    enabled
                }
            };
            #[cfg(not(target_os = "none"))]
            let irq_state = false;

            #[cfg(debug_assertions)]
            let cur_cpu = get_current_cpu_id();

            #[cfg(debug_assertions)]
            {
                if PMM_LOCK.load(Ordering::Relaxed)
                    && PMM_HOLDER_CORE.load(Ordering::Relaxed) == cur_cpu
                {
                    panic!(
                        "Recursive PMM lock detected: allocator is non-reentrant on CPU {}",
                        cur_cpu
                    );
                }
            }

            while PMM_LOCK
                .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_err()
            {
                core::hint::spin_loop();
            }

            #[cfg(debug_assertions)]
            {
                #[cfg(test)]
                {
                    CURRENT_THREAD_HOLDS_PMM.with(|c| c.set(true));
                }
                PMM_HOLDER_CORE.store(cur_cpu, Ordering::Relaxed);
            }

            PmmGuard { irq_state }
        }
    }

    impl Drop for PmmGuard {
        fn drop(&mut self) {
            #[cfg(debug_assertions)]
            {
                #[cfg(test)]
                {
                    CURRENT_THREAD_HOLDS_PMM.with(|c| c.set(false));
                }
                PMM_HOLDER_CORE.store(-1, Ordering::Relaxed);
            }
            PMM_LOCK.store(false, Ordering::Release);

            #[cfg(target_os = "none")]
            if self.irq_state {
                keira_arch::cpu::sti();
            }
            #[cfg(not(target_os = "none"))]
            let _ = self.irq_state;
        }
    }

    #[cfg(test)]
    pub static TEST_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());
}

pub use self::guard::*;
