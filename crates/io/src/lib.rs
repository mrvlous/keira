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

//! Hardware I/O drivers (VGA/FrameBuffer, Serial, PCI/PCIe, Storage, USB, Audio and TTY).

#![no_std]

pub mod bus;
pub mod framebuffer;
pub mod ps2;
pub mod rtc;
pub mod serial;
pub mod storage;
pub mod tty;
pub mod usb;
pub mod vga;

#[cfg(test)]
mod tests;

pub use self::bus::pci::{
    self, init as pci_init, pci_class_to_str, pci_read_config_u32, pci_write_config_u32, PciDevice,
    PCI_DEVICES, PCI_DEVICE_COUNT,
};
pub use self::bus::pcie::{
    self, enable_msi, init as pcie_init, read_config_u32 as pcie_read_config_u32, PCIE_ECAM_BASE,
    PCIE_INITIALIZED,
};
pub use self::framebuffer::lfb::{
    draw_char, draw_mouse_cursor, draw_pixel, draw_rect, draw_string, fill_screen,
    set_resolution as fb_set_resolution, FB_ACTIVE, FB_ADDR, FB_BPP, FB_HEIGHT, FB_PITCH, FB_WIDTH,
};
pub use self::serial::uart::{
    print as serial_print, print_hex as serial_print_hex, print_str as serial_print_str,
    print_u64 as serial_print_u64, putchar as serial_putchar,
};
pub use self::storage::ahci::{
    self, flush_dma_cache, init as ahci_init, sata_dma_transfer_slot, sata_flush_cache_slot,
    AhciBlockDevice, AHCI_DEVICE, AHCI_SECONDARY_DEVICE, AHCI_TERTIARY_DEVICE,
};
pub use self::storage::block::{
    self, flush_mounted_device, for_each_device, get_device, get_mounted_device, mount_device,
    register_device, BlockDevice,
};
pub use self::storage::ide::{
    self, identify as ide_identify, read_sector as ide_read_sector,
    write_sector as ide_write_sector, IdeBlockDevice, IDE_DEVICE,
};
pub use self::storage::nvme::{
    self, ensure_initialized as nvme_ensure_initialized, get_nvme_controller, get_nvme_stats,
    init as nvme_init, NvmeController, NvmeNamespace, NVME_CONTROLLER,
};
pub use self::storage::ramdisk::{
    self, create_ramdisk, free_current_ramdisk, RamBlockDevice, RAM_DEVICE,
};
pub use self::tty::term::{get_active_tty, switch_tty, ACTIVE_TTY};
pub use self::usb::host::{
    init as usb_init, UsbControllerInfo, USB_CONTROLLERS, USB_CONTROLLER_COUNT, USB_INITIALIZED,
};
pub use self::usb::storage::{
    build_scsi_inquiry_cbw, build_scsi_read_capacity_cbw, eject_usb_storage, mount_usb_storage,
    sys_usb_device, CommandBlockWrapper, CommandStatusWrapper, USB_CMD_EJECT, USB_CMD_MOUNT,
    USB_CMD_SCAN, USB_CMD_STATUS, USB_STORAGE_MOUNTED,
};
pub use self::vga::color::Color as VgaColor;
pub use self::vga::console::{
    backspace as vga_backspace, begin_batch as vga_begin_batch,
    clear_line_from as vga_clear_line_from, disable_kernel_log_console, end_batch as vga_end_batch,
    get_cursor_col as vga_get_cursor_col, get_cursor_row as vga_get_cursor_row,
    handle_timer_tick as vga_handle_timer_tick, init as vga_init_screen, init_logging_sink,
    kernel_log_sink, print as vga_print, print_boot_log, print_hex as vga_print_hex,
    print_str as vga_print_str, print_u64 as vga_print_u64, putchar as vga_putchar,
    set_color as vga_set_color, set_cursor_pos as vga_set_cursor_pos, with_batch as vga_with_batch,
    BatchGuard as VgaBatchGuard, ACTIVE_BG_COLOR, ACTIVE_FG_COLOR, FRAMEBUFFER_ADDR,
    FRAMEBUFFER_BPP, FRAMEBUFFER_HEIGHT, FRAMEBUFFER_MAPPED, FRAMEBUFFER_PITCH, FRAMEBUFFER_WIDTH,
    PIPE_ACTIVE, PIPE_BUFFER, PIPE_LEN, PIPE_READ_INDEX, REDIRECT_BUFFER, REDIRECT_LEN,
    REDIRECT_TO_FILE, VGA_BUSY,
};
