.. SPDX-License-Identifier: GPL-2.0-only

Kernel Boot Sequence & Initialization Pipeline
==============================================

Multistage Bootstrap Architecture
---------------------------------

The kernel boot pipeline in ``crates/kernel/src/`` transitions the machine from bare-metal firmware state into a fully preemptive multitasking monolithic kernel environment:

1. **Firmware Entry & Trampolines**: GRUB/Multiboot2 loads the kernel binary into physical RAM, passing pointer to Multiboot2 information tags in ``EBX``.
2. **Early GDT & IDT Configuration**: Constructs 64-bit Global Descriptor Table (GDT), Task State Segment (TSS) and Interrupt Descriptor Table (IDT) with exception trap gates.
3. **Memory Virtualization**: Initializes the physical buddy allocator, maps higher-half kernel memory and activates hardware paging (``CR3`` / PML4).
4. **Hardware Driver Probing**: Enumerates PCI bus controllers, initializes serial UART COM1, VGA text console, AHCI SATA, IDE storage and network adapters.
5. **SMP AP Bootstrap**: Wakes secondary CPU application processors using real-mode 16-bit INIT-SIPI-SIPI trampolines at physical address ``0x00008000``.
6. **Filesystem Mounting**: Mounts initial USTAR RAM disk (``/initrd``), dynamic DevFS (``/dev``), ProcFS (``/proc``) and root FAT/EXT4 block storage.
7. **Init Spawning**: Spawns PID 1 (``/bin/init.elf``) or directly launches the supervisor console if userland is disabled.
