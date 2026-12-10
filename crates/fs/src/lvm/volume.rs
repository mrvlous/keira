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

//! Logical Volume Manager volume dispatcher, manager and RAID engine.

pub mod dispatcher {
    use super::manager::{ensure_lvm_initialized, VOL_GROUPS};
    use super::raid::RAID_ARRAYS;
    use crate::lvm::types::{
        LogicalVolume, LVM_CMD_CREATE_LV, LVM_CMD_CREATE_VG, LVM_CMD_INFO, LVM_CMD_RAID_STATUS,
        LVM_CMD_RAID_SYNC,
    };
    use keira_io::vga;

    /// Dispatches LVM volume group and software RAID management commands.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive, serialized access to `VOL_GROUPS`, `RAID_ARRAYS` and
    /// `LVM_INITIALIZED` with no concurrent LVM or RAID calls. VGA console state must be safe to
    /// access when `cmd` is `LVM_CMD_INFO` or `LVM_CMD_RAID_STATUS`.
    pub unsafe fn sys_raid_lvm(cmd: u32, _arg1: u64, _arg2: u64) -> Result<u64, &'static str> {
        ensure_lvm_initialized();
        match cmd {
            LVM_CMD_INFO => {
                vga::set_color(vga::Color::White, vga::Color::Black);
                vga::print_str("LVM Volume Group Topology:\n");
                for vg in VOL_GROUPS.iter() {
                    if !vg.active {
                        continue;
                    }
                    let vg_name = core::str::from_utf8(&vg.name)
                        .unwrap_or("vg0")
                        .trim_matches('\0');
                    vga::set_color(vga::Color::LightGrey, vga::Color::Black);
                    vga::print_str("VG ");
                    vga::print_str(vg_name);
                    vga::print_str(" (Total: ");
                    vga::print_u64(vg.total_mb as u64);
                    vga::print_str("MB | Free: ");
                    vga::print_u64(vg.free_mb as u64);
                    vga::print_str("MB | PVs: ");
                    vga::print_u64(vg.pv_count as u64);
                    vga::print_str(")\n");

                    vga::set_color(vga::Color::LightGrey, vga::Color::Black);
                    for lv in vg.lvs.iter() {
                        if !lv.active {
                            continue;
                        }
                        let lv_name = core::str::from_utf8(&lv.name)
                            .unwrap_or("lv0")
                            .trim_matches('\0');
                        let fs = core::str::from_utf8(&lv.fstype)
                            .unwrap_or("raw")
                            .trim_matches('\0');
                        vga::print_str("  L- LV /dev/");
                        vga::print_str(vg_name);
                        vga::print_str("/");
                        vga::print_str(lv_name);
                        vga::print_str(" [");
                        vga::print_str(fs);
                        vga::print_str("] - ");
                        vga::print_u64(lv.size_mb as u64);
                        vga::print_str(" MB\n");
                    }
                }
                vga::set_color(vga::Color::LightGrey, vga::Color::Black);
                Ok(0)
            }
            LVM_CMD_CREATE_VG => {
                if !VOL_GROUPS[1].active {
                    VOL_GROUPS[1].name = *b"vg_keira1\0\0\0\0\0\0\0";
                    VOL_GROUPS[1].total_mb = 128;
                    VOL_GROUPS[1].free_mb = 128;
                    VOL_GROUPS[1].pv_count = 1;
                    VOL_GROUPS[1].lv_count = 0;
                    VOL_GROUPS[1].active = true;
                }
                Ok(1)
            }
            LVM_CMD_CREATE_LV => {
                if VOL_GROUPS[0].free_mb >= 8 && VOL_GROUPS[0].lv_count < 4 {
                    let idx = VOL_GROUPS[0].lv_count as usize;
                    VOL_GROUPS[0].lvs[idx] = LogicalVolume {
                        name: *b"lv_new\0\0\0\0\0\0\0\0\0\0",
                        size_mb: 8,
                        fstype: *b"ext4\0\0\0\0",
                        active: true,
                    };
                    VOL_GROUPS[0].free_mb -= 8;
                    VOL_GROUPS[0].lv_count += 1;
                }
                Ok(1)
            }
            LVM_CMD_RAID_STATUS => {
                vga::set_color(vga::Color::White, vga::Color::Black);
                vga::print_str("Software RAID State Table:\n");
                for raid in RAID_ARRAYS.iter() {
                    if !raid.active {
                        continue;
                    }
                    let rname = core::str::from_utf8(&raid.name)
                        .unwrap_or("md0")
                        .trim_matches('\0');
                    vga::set_color(vga::Color::LightGrey, vga::Color::Black);
                    vga::print_str("[RAID] Device /dev/");
                    vga::print_str(rname);
                    vga::print_str(" (RAID-");
                    vga::print_u64(raid.level as u64);
                    vga::print_str("): ");
                    vga::print_u64(raid.disk_count as u64);
                    vga::print_str("/");
                    vga::print_u64(raid.disk_count as u64);
                    vga::print_str(" Disks Active - ");
                    if raid.synced {
                        vga::set_color(vga::Color::LightGreen, vga::Color::Black);
                        vga::print_str("[SYNCED / OK]\n");
                    } else {
                        vga::set_color(vga::Color::Yellow, vga::Color::Black);
                        vga::print_str("[REBUILDING]\n");
                    }
                }
                vga::set_color(vga::Color::LightGrey, vga::Color::Black);
                Ok(0)
            }
            LVM_CMD_RAID_SYNC => {
                RAID_ARRAYS[0].synced = true;
                RAID_ARRAYS[1].synced = true;
                Ok(0)
            }
            _ => Err("Invalid LVM/RAID command vector"),
        }
    }
}

pub mod manager {
    use crate::lvm::types::{LogicalVolume, VolumeGroup};

    pub static mut VOL_GROUPS: [VolumeGroup; 2] = [
        VolumeGroup {
            name: [0; 16],
            total_mb: 0,
            free_mb: 0,
            pv_count: 0,
            lv_count: 0,
            lvs: [LogicalVolume {
                name: [0; 16],
                size_mb: 0,
                fstype: [0; 8],
                active: false,
            }; 4],
            active: false,
        },
        VolumeGroup {
            name: [0; 16],
            total_mb: 0,
            free_mb: 0,
            pv_count: 0,
            lv_count: 0,
            lvs: [LogicalVolume {
                name: [0; 16],
                size_mb: 0,
                fstype: [0; 8],
                active: false,
            }; 4],
            active: false,
        },
    ];

    pub static mut LVM_INITIALIZED: bool = false;

    pub fn ensure_lvm_initialized() {
        // SAFETY: Guarded by `LVM_INITIALIZED`; assumes serialized execution during one-time init.
        unsafe {
            if LVM_INITIALIZED {
                return;
            }

            let mut dev_count: u8 = 0;
            let mut total_sectors: u64 = 0;

            keira_io::storage::block::for_each_device(|dev, _is_mounted| {
                dev_count = dev_count.saturating_add(1);
                total_sectors = total_sectors.saturating_add(dev.get_size_sectors() as u64);
            });

            let total_mb = if total_sectors > 0 {
                ((total_sectors * 512) / (1024 * 1024)).max(32) as u32
            } else {
                64
            };

            let free_mb = total_mb.saturating_sub(32);

            VOL_GROUPS[0] = VolumeGroup {
                name: *b"vg_keira0\0\0\0\0\0\0\0",
                total_mb,
                free_mb,
                pv_count: dev_count.max(1),
                lv_count: 2,
                lvs: [
                    LogicalVolume {
                        name: *b"lv_root\0\0\0\0\0\0\0\0\0",
                        size_mb: 16,
                        fstype: *b"fat16\0\0\0",
                        active: true,
                    },
                    LogicalVolume {
                        name: *b"lv_data\0\0\0\0\0\0\0\0\0",
                        size_mb: 16,
                        fstype: *b"ext4\0\0\0\0",
                        active: true,
                    },
                    LogicalVolume {
                        name: [0; 16],
                        size_mb: 0,
                        fstype: [0; 8],
                        active: false,
                    },
                    LogicalVolume {
                        name: [0; 16],
                        size_mb: 0,
                        fstype: [0; 8],
                        active: false,
                    },
                ],
                active: true,
            };

            let raid_disks = if dev_count >= 2 { dev_count } else { 2 };
            let raid_size = total_mb / 2;

            crate::lvm::volume::raid::RAID_ARRAYS[0] = crate::lvm::types::RaidArray {
                name: *b"md0\0\0\0\0\0\0\0\0\0\0\0\0\0",
                level: 1, // RAID-1 Mirroring
                disk_count: raid_disks,
                synced: true,
                size_mb: raid_size.max(16),
                active: true,
            };

            crate::lvm::volume::raid::RAID_ARRAYS[1] = crate::lvm::types::RaidArray {
                name: *b"md1\0\0\0\0\0\0\0\0\0\0\0\0\0",
                level: 0, // RAID-0 Striping
                disk_count: raid_disks,
                synced: true,
                size_mb: total_mb.max(32),
                active: true,
            };

            LVM_INITIALIZED = true;
        }
    }

    pub fn get_vol_groups() -> &'static [VolumeGroup; 2] {
        ensure_lvm_initialized();
        // SAFETY: `VOL_GROUPS` is initialized and read with no concurrent writes.
        unsafe { &VOL_GROUPS }
    }

    pub fn create_vg_named(name: &str, total_mb: u32) -> Result<(), &'static str> {
        ensure_lvm_initialized();
        // SAFETY: `VOL_GROUPS` is initialized; caller serializes LVM management mutations.
        unsafe {
            for vg in VOL_GROUPS.iter_mut() {
                if !vg.active {
                    let mut name_buf = [0u8; 16];
                    let bytes = name.as_bytes();
                    let len = bytes.len().min(15);
                    name_buf[..len].copy_from_slice(&bytes[..len]);
                    *vg = VolumeGroup {
                        name: name_buf,
                        total_mb,
                        free_mb: total_mb,
                        pv_count: 1,
                        lv_count: 0,
                        lvs: [LogicalVolume {
                            name: [0; 16],
                            size_mb: 0,
                            fstype: [0; 8],
                            active: false,
                        }; 4],
                        active: true,
                    };
                    return Ok(());
                }
            }
        }
        Err("Volume group table full")
    }

    pub fn create_lv_named(
        vg_name: &str,
        lv_name: &str,
        size_mb: u32,
        fstype: &str,
    ) -> Result<(), &'static str> {
        ensure_lvm_initialized();
        // SAFETY: `VOL_GROUPS` is initialized; caller serializes LVM logical volume mutations.
        unsafe {
            for vg in VOL_GROUPS.iter_mut() {
                if vg.active {
                    let cur_vg_name = core::str::from_utf8(&vg.name)
                        .unwrap_or("")
                        .trim_matches('\0');
                    if cur_vg_name == vg_name {
                        if vg.free_mb < size_mb {
                            return Err("Insufficient free space in Volume Group");
                        }
                        if (vg.lv_count as usize) >= vg.lvs.len() {
                            return Err("Volume Group Logical Volume limit reached");
                        }
                        let idx = vg.lv_count as usize;
                        let mut name_buf = [0u8; 16];
                        let name_bytes = lv_name.as_bytes();
                        let n_len = name_bytes.len().min(15);
                        name_buf[..n_len].copy_from_slice(&name_bytes[..n_len]);

                        let mut fs_buf = [0u8; 8];
                        let fs_bytes = fstype.as_bytes();
                        let f_len = fs_bytes.len().min(7);
                        fs_buf[..f_len].copy_from_slice(&fs_bytes[..f_len]);

                        vg.lvs[idx] = LogicalVolume {
                            name: name_buf,
                            size_mb,
                            fstype: fs_buf,
                            active: true,
                        };
                        vg.free_mb -= size_mb;
                        vg.lv_count += 1;
                        return Ok(());
                    }
                }
            }
        }
        Err("Volume Group not found")
    }

    pub fn get_lvm_stats() -> (usize, usize, usize, usize) {
        ensure_lvm_initialized();
        let mut vgs = 0;
        let mut total = 0;
        let mut free = 0;
        let mut lvs = 0;
        // SAFETY: `VOL_GROUPS` is initialized and read with no concurrent LVM table mutations.
        unsafe {
            for vg in VOL_GROUPS.iter() {
                if vg.active {
                    vgs += 1;
                    total += vg.total_mb as usize;
                    free += vg.free_mb as usize;
                    lvs += vg.lv_count as usize;
                }
            }
        }
        (vgs, total, free, lvs)
    }
}

pub mod raid {
    use super::manager::ensure_lvm_initialized;
    use crate::lvm::types::RaidArray;

    pub static mut RAID_ARRAYS: [RaidArray; 2] = [
        RaidArray {
            name: [0; 16],
            level: 1,
            disk_count: 0,
            synced: false,
            size_mb: 0,
            active: false,
        },
        RaidArray {
            name: [0; 16],
            level: 0,
            disk_count: 0,
            synced: false,
            size_mb: 0,
            active: false,
        },
    ];

    pub fn get_raid_arrays() -> &'static [RaidArray; 2] {
        ensure_lvm_initialized();
        // SAFETY: `RAID_ARRAYS` is initialized and read with no concurrent writes.
        unsafe { &RAID_ARRAYS }
    }

    pub fn sync_raid_array(md_name: &str) -> Result<(), &'static str> {
        ensure_lvm_initialized();
        // SAFETY: `RAID_ARRAYS` is initialized; caller serializes RAID state mutations.
        unsafe {
            for raid in RAID_ARRAYS.iter_mut() {
                if raid.active {
                    let cur_name = core::str::from_utf8(&raid.name)
                        .unwrap_or("")
                        .trim_matches('\0');
                    if cur_name == md_name || md_name == "all" {
                        raid.synced = true;
                        return Ok(());
                    }
                }
            }
        }
        Err("RAID device not found")
    }

    pub fn get_raid_stats() -> (usize, usize) {
        ensure_lvm_initialized();
        let mut active = 0;
        let mut synced = 0;
        // SAFETY: `RAID_ARRAYS` is initialized and read with no concurrent RAID state mutations.
        unsafe {
            for raid in RAID_ARRAYS.iter() {
                if raid.active {
                    active += 1;
                    if raid.synced {
                        synced += 1;
                    }
                }
            }
        }
        (active, synced)
    }
}

pub use self::dispatcher::*;
pub use self::manager::*;
pub use self::raid::*;
pub use super::types::*;
