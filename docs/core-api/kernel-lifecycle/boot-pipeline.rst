.. SPDX-License-Identifier: GPL-2.0-only

Kernel Boot Sequence & Initialization Pipeline
==============================================

Multistage Bootstrap Architecture
---------------------------------

The kernel boot pipeline in ``crates/kernel/src/`` transitions the machine from bare-metal firmware state into a fully preemptive multitasking monolithic kernel environment:

1. **Firmware Entry & Trampolines**: GRUB/Multiboot2 loads the kernel binary into physical RAM, passing pointer to Multiboot2 information tags in ``EBX``.
2. **Early GDT & IDT Configuration**: Constructs 64-bit Global Descriptor Table (GDT), Task State Segment (TSS) and Interrupt Descriptor Table (IDT) with exception trap gates.
3. **Memory Initialization**: Initializes the binary buddy physical page allocator and preserves the 1 GiB identity mapping on ``x86_64`` (or flat Protected Mode addressing on ``i686``) alongside per-process VMA regions.
4. **Hardware Driver Probing**: Enumerates PCI bus controllers, initializes serial UART COM1, VGA/framebuffer console, AHCI SATA, IDE storage and network adapters.
5. **SMP AP Bootstrap**: Wakes secondary CPU application processors using real-mode 16-bit INIT-SIPI-SIPI trampolines at physical address ``0x00008000``.
6. **Filesystem Mounting**: Mounts dynamic DevFS (``/dev``), ProcFS (``/proc``), SysFS (``/sys``) and detected root FAT16 / EXT4 / USTAR initrd storage.
7. **Init Spawning**: Launches PID 1 from the ``init=<path>`` override when present, otherwise ``/bin/init`` when staged, followed by ``/bin/sh``; when userland is omitted or ``console=ring0`` is set, it enters the Ring 0 supervisor console (``ring0@keira:/#``) directly.
