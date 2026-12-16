# SPDX-License-Identifier: GPL-2.0-only
#
# Copyright (C) 2026 Moh. Ananda Firmansyah Putra
#
# This program is free software; you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation; version 2 of the License.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
# GNU General Public License for more details.

"""Verifies all 41 Ring 0 supervisor diagnostic commands and aliases."""

def verify_all_supervisor_cmds(proc, mon, arch):
    """Executes all 41 Ring 0 supervisor commands and captures screenshots."""
    print(f"  [SUPERVISOR] Testing all 41 Ring 0 commands + aliases ({arch})...")
    ok_help, vga_help = mon.send_cmd_wait(proc, "help", marker="rnginfo, entropy", timeout=4.0)
    if not ok_help or "insmod" not in vga_help:
        print(f"  [FAIL] Updated help output check failed ({arch}):\n{vga_help}")
        return False
    mon.capture_screenshot("sup_help", arch)

    cmds_batch_1 = [
        "system", "system -s", "cpu", "cpu -f", "smp", "memory", "memory -s", "mem -z",
        "buddyinfo", "buddy -v", "slabinfo", "slab", "devices", "pci", "drivers",
        "lsmod", "insmod e2e_mod 16384", "modinfo e2e_mod", "rmmod e2e_mod",
        "regs", "irq", "disk", "dcache", "icache", "mount", "pipes",
    ]
    for cmd in cmds_batch_1:
        ok, output = mon.send_cmd_wait(
            proc, cmd, timeout=3.0, delay=0.22, prompt_prefix="ring0@keira:"
        )
        if not ok or "Unknown command" in output or "PANIC" in output:
            print(f"  [FAIL] Supervisor command failed ({arch}): {cmd}\n{output}")
            return False
    mon.capture_screenshot("sup_cmds_1", arch)

    cmds_batch_2 = [
        "daemons", "kthreads -f", "daemons -r", "sync", "syslog", "dmesg",
        "unwind", "watchpoint", "watchpoint list", "pidinfo", "procs",
        "secinfo", "mitigations", "aslrinfo", "aslr", "rnginfo", "entropy",
        "rlimit", "limit", "unixsock -v", "unix", "vmainfo", "vma",
        "waitqueue -v", "wq", "workqueue -t", "workqueue -f", "kworker",
        "pollinfo", "poll", "selectinfo", "select", "power status",
        "poweroff -h", "reboot -h",
    ]
    for cmd in cmds_batch_2:
        ok, output = mon.send_cmd_wait(
            proc, cmd, timeout=3.0, delay=0.22, prompt_prefix="ring0@keira:"
        )
        if not ok or "Unknown command" in output or "PANIC" in output:
            print(f"  [FAIL] Supervisor command failed ({arch}): {cmd}\n{output}")
            return False
    mon.capture_screenshot("sup_cmds_2", arch)

    ok_wipe, _ = mon.send_cmd_wait(
        proc, "wipe", timeout=3.0, delay=0.35, prompt_prefix="ring0@keira:"
    )
    mon.capture_screenshot("sup_wipe", arch)
    if not ok_wipe:
        return False
    print(f"  [PASS] All supervisor commands verified ({arch})")
    return True
