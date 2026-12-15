.. SPDX-License-Identifier: GPL-2.0-only

Tutorial: Developing Hardware Device Drivers
============================================

This tutorial guides developers through writing, initializing and registering hardware device drivers in Keira Kernel, covering PCI bus discovery, Memory-Mapped I/O (MMIO), DMA allocation and interrupt routing.

1. Hardware Abstraction Layers
==============================

Keira structures drivers into specialized crates and abstraction layers:

.. code-block:: text

   graph TD
       PCI["PCI Bus Scan (keira_io::bus::pci)"] --> Discovery["Vendor & Device ID Match"]
       Discovery --> Init["Driver Initialization Routine"]
       Init --> MMIO["VMM Identity / Virtual Page Mapping"]
       Init --> DMA["PMM Contiguous Physical DMA Pool"]
       Init --> IRQ["IDT Interrupt Gate & APIC/PIC Routing"]
       Init --> Subsystem["Subsystem Trait Registration (Block, Net, Char)"]

2. Step 1: PCI Device Probing
=============================

PCI devices report standard configuration headers. Identify your hardware:

* **Vendor ID**: 16-bit identifier (e.g. ``0x8086`` for Intel, ``0x10EC`` for Realtek).
* **Device ID**: 16-bit hardware identifier.
* **Base Address Registers (BARs)**: Indicate port I/O ranges or physical MMIO addresses.

In ``crates/io/src/bus/pci.rs``:

.. code-block:: rust

   pci::scanner::init();
   // Query discovered PCI devices registered in PCI_DEVICES (up to 32 slots)

3. Step 2: Mapping MMIO & Allocating DMA
========================================

Device registers are mapped into kernel virtual address space:

.. code-block:: rust

   use keira_mem::dma::alloc_dma_buffer;
   use keira_mem::vmm::mapping::map_page;
   use keira_mem::vmm::table::{PAGE_NO_CACHE, PAGE_PRESENT, PAGE_WRITABLE};

   pub struct MyDriver {
       mmio_base: u64,
       dma_buffer: u64,
       dma_phys: u64,
   }

   impl MyDriver {
       pub fn new(bar0_phys: u64) -> Result<Self, &'static str> {
           // 1. Map physical MMIO frame with Cache-Disable flags
           let mmio_virt = bar0_phys;
           let flags = PAGE_PRESENT | PAGE_WRITABLE | PAGE_NO_CACHE;
           // SAFETY: Valid identity-mapped kernel page tables and exclusive MMIO range.
           unsafe {
               map_page(mmio_virt, bar0_phys, flags)?;
           }

           // 2. Allocate physically contiguous 32-bit DMA ring buffer
           let dma = alloc_dma_buffer(8192)?;

           Ok(Self {
               mmio_base: mmio_virt,
               dma_buffer: dma.vaddr,
               dma_phys: dma.paddr,
           })
       }
   }

4. Step 3: Registering with Subsystem
=====================================

If writing a block storage driver (e.g. NVMe, AHCI, Ramdisk), implement ``BlockDevice`` from ``crates/io/src/storage/block.rs``:

.. code-block:: rust

   use keira_io::storage::block::BlockDevice;

   impl BlockDevice for MyDriver {
       fn read_sector(&self, sector: u32, buffer: &mut [u8; 512]) -> Result<(), &'static str> {
           // Device-specific DMA command dispatch
           Ok(())
       }

       fn write_sector(&self, sector: u32, buffer: &[u8; 512]) -> Result<(), &'static str> {
           Ok(())
       }

       fn get_size_sectors(&self) -> u32 {
           0
       }

       fn get_name(&self) -> &'static str {
           "mydev0"
       }
   }

Expose the initialized driver instance through ``keira_io::storage`` and wire it into the VFS block device router in ``crates/fs/src/``.
