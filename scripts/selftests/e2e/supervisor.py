#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
#
# Ring 0 Supervisor Console Command Verification
# Copyright (C) 2026 Moh. Ananda Firmansyah Putra

"""Verifies all 41 Ring 0 supervisor diagnostic commands and aliases."""


def verify_all_supervisor_cmds(proc, mon, arch):
    """Executes all 41 Ring 0 supervisor commands and captures screenshots."""
    print(f"  [SUPERVISOR] Testing all 41 Ring 0 commands + aliases ({arch})...")
    ok_help, vga_help = mon.send_cmd_wait(proc, "help", marker="rnginfo, rlimit", timeout=4.0)
    if not ok_help or "insmod" not in vga_help:
        print(f"  [FAIL] Updated help output check failed ({arch}):\n{vga_help}")
        return False
    mon.capture_screenshot("sup_help", arch)

    cmds_batch_1 = [
        "system", "cpu", "smp", "memory", "mem -z", "buddyinfo", "buddy -v",
        "slabinfo", "slab", "devices", "pci", "drivers",
        "lsmod", "insmod e2e_mod 16384", "modinfo e2e_mod", "rmmod e2e_mod",
        "regs", "irq", "disk", "dcache", "icache", "mount", "pipes",
    ]
    for cmd in cmds_batch_1:
        mon.send_cmd_wait(proc, cmd, timeout=3.0, delay=0.22, prompt_prefix="ring0@keira:")
    vga1 = mon.get_vga_text()
    mon.capture_screenshot("sup_cmds_1", arch)
    if "Unknown command" in vga1:
        print(f"  [FAIL] Unknown command in sup batch 1 ({arch}):\n{vga1}")
        return False

    cmds_batch_2 = [
        "daemons", "kthreads -f", "daemons -r", "sync", "syslog", "dmesg",
        "unwind", "watchpoint", "pidinfo", "procs", "secinfo", "mitigations",
        "aslrinfo", "aslr", "rnginfo", "entropy", "rlimit", "limit",
        "unixsock", "unix", "vmainfo", "vma", "waitqueue -v", "wq",
        "workqueue -t", "workqueue -f", "kworker", "pollinfo", "poll",
        "selectinfo", "select", "power status",
    ]
    for cmd in cmds_batch_2:
        mon.send_cmd_wait(proc, cmd, timeout=3.0, delay=0.22, prompt_prefix="ring0@keira:")
    vga2 = mon.get_vga_text()
    mon.capture_screenshot("sup_cmds_2", arch)
    if "Unknown command" in vga2 or "PANIC" in vga2:
        print(f"  [FAIL] Unexpected error in sup batch 2 ({arch}):\n{vga2}")
        return False

    ok_wipe, _ = mon.send_cmd_wait(
        proc, "wipe", timeout=3.0, delay=0.35, prompt_prefix="ring0@keira:"
    )
    mon.capture_screenshot("sup_wipe", arch)
    if not ok_wipe:
        return False
    print(f"  [PASS] All supervisor commands verified ({arch})")
    return True
