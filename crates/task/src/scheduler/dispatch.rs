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

//! Periodic timer tick dispatch and task preemption routines.

pub mod tick {
    use core::sync::atomic::Ordering;
    use keira_io::vga;
    use keira_mem::vmm;

    use crate::scheduler::core::{
        get_boot_kernel_stack, main_kernel_stack, set_kernel_stack, CURRENT_TASK_IDX,
        SCHEDULER_INITIALIZED, SCHEDULER_LOCK, TASKS, TASK_STACK_SIZE, TOTAL_CONTEXT_SWITCHES,
        TOTAL_SCHEDULER_TICKS,
    };
    use crate::scheduler::work_stealing::{pick_next_task, push_local};
    use crate::types::TaskState;

    /// Advances scheduler tick accounting and returns the next runnable task stack pointer.
    ///
    /// # Safety
    ///
    /// Must only be called from the Ring 0 timer interrupt handler with local interrupts
    /// disabled and `current_rsp` pointing to a valid saved interrupt stack frame for the
    /// interrupted task. The caller must guarantee serialized access to `TASKS`,
    /// `CURRENT_TASK_IDX` and the current core's runqueue without nested preemption or
    /// concurrent unsynchronized mutation of the active task slots. Every runnable task
    /// in `TASKS` must carry a valid `pml4_phys` page table root, valid `rsp` context
    /// frame, valid `stack_addr` (or boot kernel stack fallback) for `set_kernel_stack`
    /// and a canonical `tls` base when non-zero on `x86_64`.
    #[no_mangle]
    pub unsafe extern "C" fn schedule_tick(current_rsp: u64) -> u64 {
        let core_id = keira_arch::cpu::get_current_core_id();
        if core_id == 0 {
            vga::handle_timer_tick();
        }
        keira_arch::power::acpi::record_cpu_heartbeat();

        if !SCHEDULER_INITIALIZED {
            return current_rsp;
        }

        TOTAL_SCHEDULER_TICKS.fetch_add(1, Ordering::Relaxed);

        let Some(_sched_guard) = SCHEDULER_LOCK.try_lock() else {
            return current_rsp;
        };

        #[cfg(target_arch = "x86_64")]
        let current_idx = {
            let percpu_idx = keira_arch::cpu::get_current_percpu().current_task_id as usize;
            if percpu_idx < TASKS.len() {
                percpu_idx
            } else if core_id == 0 {
                CURRENT_TASK_IDX
            } else {
                return current_rsp;
            }
        };
        #[cfg(not(target_arch = "x86_64"))]
        let current_idx = if core_id == 0 {
            CURRENT_TASK_IDX
        } else {
            return current_rsp;
        };

        crate::cgroups::refill_cgroup_credits();
        crate::cgroups::account_task_cpu_tick(current_idx);
        if let Some(ref mut task) = TASKS[current_idx] {
            task.cpu_ticks += 1;
            if task.state == TaskState::Running || task.state == TaskState::Ready {
                task.rsp = current_rsp;
                task.state = TaskState::Ready;
            } else if task.state == TaskState::Blocked {
                task.rsp = current_rsp;
            }
        }

        let candidate = pick_next_task(core_id, current_idx);

        if let Some(next_idx) = candidate {
            if let Some(ref mut task) = TASKS[next_idx] {
                if task.state == TaskState::Ready {
                    #[cfg(target_arch = "x86_64")]
                    let next_tls = task.tls;
                    let next_pml4 = task.pml4_phys;
                    let next_stack_addr = task.stack_addr;
                    let next_rsp = task.rsp;
                    task.state = TaskState::Running;
                    task.on_cpu = true;
                    if next_idx != current_idx {
                        TOTAL_CONTEXT_SWITCHES.fetch_add(1, Ordering::Relaxed);
                        task.switches += 1;
                    }

                    if current_idx != next_idx {
                        if let Some(ref mut cur) = TASKS[current_idx] {
                            cur.on_cpu = false;
                            if current_idx != 0 && cur.state == TaskState::Ready {
                                push_local(core_id, current_idx);
                            }
                        }
                    }

                    CURRENT_TASK_IDX = next_idx;
                    #[cfg(target_arch = "x86_64")]
                    {
                        keira_arch::cpu::get_current_percpu().current_task_id = next_idx as u64;
                    }

                    vmm::switch_address_space(next_pml4);
                    #[cfg(target_arch = "x86")]
                    crate::scheduler::i686_mem::switch_user_memory(current_idx, next_idx);
                    if next_stack_addr != 0 {
                        let kstack = (next_stack_addr + TASK_STACK_SIZE) as usize;
                        set_kernel_stack(kstack);
                    } else {
                        let boot_stack = get_boot_kernel_stack();
                        let kstack = if boot_stack != 0 {
                            boot_stack
                        } else {
                            main_kernel_stack as usize
                        };
                        if kstack != 0 {
                            set_kernel_stack(kstack);
                        }
                    }

                    #[cfg(target_arch = "x86_64")]
                    keira_arch::cpu::control::msr::wrmsr(
                        keira_arch::cpu::control::msr::IA32_FS_BASE_MSR,
                        next_tls,
                    );

                    return next_rsp;
                }
            }
        }

        if core_id == 0 {
            if let Some(ref mut main_task) = TASKS[0] {
                if main_task.state == TaskState::Ready {
                    let main_pml4 = main_task.pml4_phys;
                    let main_rsp = main_task.rsp;
                    main_task.state = TaskState::Running;
                    main_task.on_cpu = true;
                    if current_idx != 0 {
                        TOTAL_CONTEXT_SWITCHES.fetch_add(1, Ordering::Relaxed);
                        main_task.switches += 1;
                        if let Some(ref mut cur) = TASKS[current_idx] {
                            cur.on_cpu = false;
                            if cur.state == TaskState::Ready {
                                push_local(core_id, current_idx);
                            }
                        }
                    }

                    CURRENT_TASK_IDX = 0;
                    #[cfg(target_arch = "x86_64")]
                    {
                        keira_arch::cpu::get_current_percpu().current_task_id = 0;
                        keira_arch::cpu::control::msr::wrmsr(
                            keira_arch::cpu::control::msr::IA32_FS_BASE_MSR,
                            0,
                        );
                    }
                    vmm::switch_address_space(main_pml4);
                    #[cfg(target_arch = "x86")]
                    crate::scheduler::i686_mem::switch_user_memory(current_idx, 0);
                    let boot_stack = get_boot_kernel_stack();
                    let kstack = if boot_stack != 0 {
                        boot_stack
                    } else {
                        main_kernel_stack as usize
                    };
                    if kstack != 0 {
                        set_kernel_stack(kstack);
                    }
                    return main_rsp;
                }
            }
        }

        if let Some(ref mut cur) = TASKS[current_idx] {
            if cur.state == TaskState::Ready {
                cur.state = TaskState::Running;
            }
        }

        current_rsp
    }
}

pub use self::tick::*;
