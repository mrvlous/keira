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

//! ACPI topology parsing, APIC identity mapping and multi-core SMP bootstrap.

use keira_mem::vmm;

/// Identity-maps physical ACPI table pages above the early 1 GiB huge-page region.
///
/// # Safety
/// Caller guarantees VMM and PMM are initialized and no concurrent boot page-table edits occur.
unsafe fn map_acpi_phys_range(phys_addr: u64, size: usize) {
    if size == 0 {
        return;
    }
    let start_page = phys_addr & !(keira_mem::pmm::PAGE_SIZE - 1);
    let end_addr = phys_addr.saturating_add(size as u64).saturating_sub(1);
    let end_page = end_addr & !(keira_mem::pmm::PAGE_SIZE - 1);
    let mut page = start_page;
    while page <= end_page {
        if page >= 0x4000_0000 {
            let _ = vmm::map_page(page, page, vmm::PAGE_PRESENT);
        }
        page = page.saturating_add(keira_mem::pmm::PAGE_SIZE);
    }
}

/// Initialize ACPI tables, High-Precision Event Timer and symmetric multi-processing.
///
/// # Safety
/// Caller guarantees virtual memory management and page tables are active.
pub unsafe fn init_smp_and_timers(acpi_rsdp_ptr: u64) {
    // Identity map Local APIC (0xFEE00000) and I/O APIC (0xFEC00000) MMIO registers
    let _ = vmm::map_page(0xFEE0_0000, 0xFEE0_0000, vmm::PAGE_WRITABLE);
    let _ = vmm::map_page(0xFEC0_0000, 0xFEC0_0000, vmm::PAGE_WRITABLE);

    // Initialize ACPI table parser and discover motherboard APIC topology
    if acpi_rsdp_ptr != 0 {
        keira_arch::power::acpi::init_from_rsdp_with_mapper(
            acpi_rsdp_ptr,
            Some(map_acpi_phys_range),
        );
    } else {
        keira_arch::power::acpi::init_with_mapper(Some(map_acpi_phys_range));
    }

    // Map and initialize High-Precision Event Timer (HPET) MMIO registers
    let hpet_phys = if keira_arch::power::acpi::ACPI_TOPOLOGY.hpet_found {
        keira_arch::power::acpi::ACPI_TOPOLOGY.hpet_address
    } else {
        keira_arch::timers::DEFAULT_HPET_BASE
    };
    if hpet_phys >= 0x4000_0000 {
        let _ = vmm::map_page(hpet_phys, hpet_phys, vmm::PAGE_WRITABLE);
    }
    let hpet_ok = keira_arch::timers::hpet::init_at(hpet_phys).is_ok();

    keira_arch::smp::init_smp();

    if keira_arch::power::acpi::ACPI_TOPOLOGY.madt_found {
        keira_core::pr_info!(
            "acpi",
            "MADT parsed: ACPI APIC multi-core topology discovered"
        );
    } else {
        keira_core::pr_info!("acpi", "MADT not present; using baseline CPU topology");
    }
    if hpet_ok {
        keira_core::pr_info!("hpet", "MMIO register space mapped and timer calibrated");
    } else {
        keira_core::pr_warn!(
            "hpet",
            "HPET device absent at {:#x}; using PIT clock fallback",
            hpet_phys
        );
    }
}

pub mod topology {
    pub use super::init_smp_and_timers;
}
