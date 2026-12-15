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

//! Architecture subsystem integration tests.

use super::*;

#[test]
fn test_posix_timer_lifecycle() {
    // SAFETY: Test assumes single-threaded access to the global POSIX `TIMER_TABLE` state.
    unsafe {
        let (active0, _expirations) = timer::get_timer_stats();
        assert!(active0 >= 1);

        let id = timer::create_timer(timer::CLOCK_MONOTONIC, 50).expect("Create timer failed");
        assert!(id >= 2);

        let table = timer::get_timer_table();
        assert!(table
            .iter()
            .any(|t| t.active && t.timer_id == id && t.interval_ms == 50));

        timer::cancel_timer(id).expect("Cancel failed");
    }
}

#[test]
fn test_perf_telemetry_and_reset() {
    // SAFETY: Test assumes serialized access to global PMU state without concurrent resets.
    unsafe {
        let snap = perf::get_perf_telemetry();
        assert!(snap.pmu_enabled);
        assert_eq!(snap.tsc_hz, 2_400_000_000);

        perf::reset_perf_counters();
    }
}

#[test]
fn test_irq_telemetry_counters() {
    let before = irq_get_total();
    isr_handler(32);
    let after = irq_get_total();
    assert_eq!(after, before + 1);
    assert!(irq_get_counter(32) >= 1);
    assert_eq!(irq_get_counter(256), 0);
}

#[test]
fn test_smp_boot_barrier_synchronization() {
    smp_barrier_reset(1);
    assert_eq!(smp_barrier_count(), 1);
    let count = smp_barrier_arrive();
    assert_eq!(count, 2);
    assert_eq!(smp_barrier_count(), 2);
    smp_barrier_reset(1);
    assert_eq!(smp_barrier_count(), 1);
}

#[test]
fn test_ipi_delivery_dispatch() {
    interrupts::smp::send_ipi(1, 0xFD);
    interrupts::smp::send_init_ipi(1);
    interrupts::smp::send_startup_ipi(1, 0x08);
    interrupts::smp::send_ipi_all_excluding_self(0xFD);
}

#[test]
fn test_tlb_shootdown_uniprocessor_and_stats() {
    let (initial_shootdowns, initial_ipis) = interrupts::smp::get_tlb_shootdown_stats();

    // Specific virtual page invalidation
    interrupts::smp::tlb_shootdown(0x400000);
    let (shootdowns1, _) = interrupts::smp::get_tlb_shootdown_stats();
    assert_eq!(shootdowns1, initial_shootdowns + 1);

    // Complete TLB flush (CR3 reload)
    interrupts::smp::tlb_shootdown(0);
    let (shootdowns2, ipis2) = interrupts::smp::get_tlb_shootdown_stats();
    assert_eq!(shootdowns2, initial_shootdowns + 2);
    assert_eq!(ipis2, initial_ipis);
}

#[test]
fn test_tlb_shootdown_handler_execution() {
    // Invoke handler directly to simulate Vector 0xFD delivery
    interrupts::smp::tlb_shootdown_handler();
}

#[test]
fn test_resched_ipi_delivery_and_stats() {
    let (initial_sent, initial_rcvd) = interrupts::smp::get_resched_ipi_stats();

    interrupts::smp::smp_send_reschedule(0);
    interrupts::smp::smp_send_reschedule_all_excluding_self();

    let (sent, rcvd) = interrupts::smp::get_resched_ipi_stats();
    assert_eq!(sent, initial_sent);
    assert_eq!(rcvd, initial_rcvd);
}

#[test]
fn test_resched_ipi_handler_execution() {
    let (_, rcvd_before) = interrupts::smp::get_resched_ipi_stats();
    interrupts::smp::reschedule_ipi_handler();
    let (_, rcvd_after) = interrupts::smp::get_resched_ipi_stats();
    assert_eq!(rcvd_after, rcvd_before + 1);
}

#[test]
fn test_cpu_security_features_detection_and_mitigations() {
    let features = cpu::security::detect_security_features();
    assert!(features.has_wp);
    assert!(features.wp_active);

    // SAFETY: Updates atomic security bits using host feature mocks or Ring 0 control registers.
    let updated = unsafe { cpu::security::enable_hardware_mitigations() };
    assert!(updated.wp_active);

    let cached = cpu::security::get_security_features();
    assert_eq!(cached, updated);
}

#[test]
fn test_cpu_entropy_features_detection_and_generation() {
    let entropy_feat = cpu::entropy::detect_entropy_features();
    let cached = cpu::entropy::get_entropy_features();
    assert_eq!(entropy_feat, cached);

    let r64_1 = cpu::entropy::get_entropy_u64();
    let r64_2 = cpu::entropy::get_entropy_u64();
    assert_ne!(r64_1, 0);
    assert_ne!(r64_2, 0);

    let r32_1 = cpu::entropy::get_entropy_u32();
    let r32_2 = cpu::entropy::get_entropy_u32();
    assert_ne!(r32_1, 0);
    assert_ne!(r32_2, 0);
}
