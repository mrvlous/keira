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

//! Emergency diagnostic and help utilities.

pub mod misc {
    pub mod help {
        use keira_io::vga;

        pub fn run(parts: &mut core::str::SplitWhitespace) {
            if let Some(arg) = parts.next() {
                if arg == "-h" || arg == "--help" {
                    vga::print_str("Usage: help [-h]\n\n");
                    vga::print_str(
                        "Description:\n  List built-in Ring 0 supervisor commands and aliases.\n\n",
                    );
                    vga::print_str("Options:\n  -h, --help    Show this help reference and exit\n");
                    return;
                }
                vga::set_color(vga::Color::LightGrey, vga::Color::Black);
                vga::print_str("Type '");
                vga::print_str(arg);
                vga::print_str(" --help' for command-specific options.\n");
                return;
            }

            let bg = vga::Color::Black;
            let fg = vga::Color::White;

            vga::set_color(fg, bg);
            vga::print_str(concat!(
                "Keira Kernel Diagnostic Console (Ring 0 v",
                env!("CARGO_PKG_VERSION"),
                ")\n\n",
                "Diagnostics & Storage:\n",
                "  system                Display system summary, version and uptime\n",
                "  cpu, smp              Processor topology, features and SMP cores\n",
                "  memory, mem           Physical memory allocation and zone telemetry\n",
                "  buddyinfo, buddy      Buddy allocator free page orders and zones\n",
                "  slabinfo, slab        Kernel slab object caches and CPU depot magazines\n",
                "  devices, pci          PCI hardware buses and peripheral devices\n",
                "  drivers               Registered kernel device drivers and bindings\n",
                "  lsmod, insmod         Inspect, load, query or unload kernel modules\n",
                "  rmmod, modinfo        Manage dynamically loaded Ring 0 ELF modules\n",
                "  regs, irq             CPU control registers and interrupt counters\n",
                "  disk, mount           Block devices and VFS mount points\n",
                "  dcache, icache        VFS dentry and inode cache telemetry\n\n",
                "Security & IPC:\n",
                "  pidinfo, procs        Process hierarchy, states and PID metrics\n",
                "  secinfo, mitigations  Hardware CPU security mitigations and hardening\n",
                "  aslrinfo, aslr        ASLR randomization offsets and entropy policy\n",
                "  rnginfo, entropy      Silicon entropy source and PRNG fallback health\n",
                "  rlimit, limit         Process resource limits and sandbox quotas\n",
                "  pipes, unixsock, unix IPC anonymous pipes and UNIX domain sockets\n",
                "  vmainfo, vma          Virtual memory areas and address space maps\n",
                "  pollinfo, poll        POSIX poll event multiplexing descriptor tables\n",
                "  selectinfo, select    POSIX select fd_set multiplexing telemetry\n",
                "  waitqueue, wq         Kernel wait queues and condition synchronization\n\n",
                "Control & Lifecycle:\n",
                "  daemons, kthreads     Active Ring 0 background kernel daemons\n",
                "  workqueue, kworker    Deferred kernel workqueues and kworker pool\n",
                "  unwind, watchpoint    Stack unwinding and hardware DR0-DR3 watchpoints\n",
                "  syslog, dmesg         Circular kernel logging buffer messages\n",
                "  sync, wipe            Flush dirty cache buffers and clear VGA console\n",
                "  sh, run <elf>         Launch Ring 3 shell or execute ELF binary\n",
                "  reset, reboot         ACPI/PS2 reboot system\n",
                "  power, poweroff, shutdown  Query ACPI state or power off system\n\n",
                "Type '<cmd> --help' for options. Press Tab for completion.\n"
            ));
        }
    }
    pub use self::help::*;
}

pub use self::misc::help;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_util_commands_help_invocation() {
        let mut args = "help --help".split_whitespace();
        args.next();
        help::run(&mut args);
    }
}
