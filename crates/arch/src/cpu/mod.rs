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

//! x86/x86_64 CPU instructions, control registers, MSRs and per-CPU data structures.
//!
//! Subdivided into dedicated modules for port-mapped I/O, control registers,
//! CPU assembly intrinsics and per-CPU hardware execution state.

pub mod control;
pub mod entropy;
pub mod instructions;
pub mod percpu;
pub mod port;
pub mod security;

pub use entropy::{
    detect_entropy_features, get_entropy_features, get_entropy_u32, get_entropy_u64,
    CpuEntropyFeatures,
};
pub use security::{
    detect_security_features, enable_hardware_mitigations, get_security_features,
    CpuSecurityFeatures,
};

pub use control::{
    enable_pat_write_combining, pat_supported, rdmsr, read_cr0, read_cr2, read_cr3, read_cr4,
    read_rflags, write_cr0, write_cr3, write_cr4, wrmsr, AMD_HARDWARE_THERMAL_STATUS_MSR,
    IA32_APIC_BASE_MSR, IA32_EFER_MSR, IA32_FMASK_MSR, IA32_FS_BASE_MSR, IA32_GS_BASE_MSR,
    IA32_KERNEL_GS_BASE_MSR, IA32_LSTAR_MSR, IA32_PAT_MSR, IA32_PERF_STATUS_MSR, IA32_STAR_MSR,
    IA32_TEMPERATURE_TARGET_MSR, IA32_THERM_STATUS_MSR,
};
pub use instructions::{cli, hlt, invlpg, pause, rdtsc, sti};
#[cfg(target_arch = "x86")]
pub use percpu::get_i686_user_ctx;
pub use percpu::{
    get_current_core_id, get_current_kernel_stack, get_current_percpu, get_percpu, init_percpu,
    init_percpu_data, load_percpu_msrs, set_current_kernel_stack, KernelStack, PerCpu,
    PER_CPU_DATA, PER_CPU_STACKS, PER_CPU_STACK_SIZE,
};
pub use port::{inb, inl, inw, io_wait, outb, outl, outw};

/// Compatibility re-export module for `cpu::msr`.
pub mod msr {
    pub use super::control::*;
}

/// Compatibility re-export module for `cpu::registers`.
pub mod registers {
    pub use super::control::*;
}

/// Executes raw CPUID query returning `(EAX, EBX, ECX, EDX)`.
///
/// # Safety
/// Caller must run on an x86/x86_64 processor supporting `cpuid` with valid leaf/subleaf operands.
#[cfg(target_os = "none")]
#[inline(always)]
pub(super) unsafe fn raw_cpuid(leaf: u32, subleaf: u32) -> (u32, u32, u32, u32) {
    #[cfg(target_arch = "x86_64")]
    {
        let res = core::arch::x86_64::__cpuid_count(leaf, subleaf);
        (res.eax, res.ebx, res.ecx, res.edx)
    }
    #[cfg(target_arch = "x86")]
    {
        let res = core::arch::x86::__cpuid_count(leaf, subleaf);
        (res.eax, res.ebx, res.ecx, res.edx)
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    {
        let _ = (leaf, subleaf);
        (0, 0, 0, 0)
    }
}
