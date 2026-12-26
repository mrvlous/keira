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

//! Filesystem abstraction layer (VFS, FAT16, Ext4, Tar/Initrd, ELF, Character Devices, Locks, LVM).

#![no_std]
#![allow(static_mut_refs)]

pub mod cache;
pub mod dev;
pub mod elf;
pub mod ext4;
pub mod fat;
pub mod lock;
pub mod lvm;
pub mod proc;
pub mod tar;
pub mod vfs;

pub use cache::{
    clear_page_cache, dcache_add, dcache_add_negative, dcache_clear, dcache_invalidate,
    dcache_lookup, dcache_stats, find_page_index, flush_dirty_pages, get_page_cache_stats,
    icache_clear, icache_flush_dirty, icache_insert, icache_invalidate, icache_lookup,
    icache_mark_dirty, icache_stats, icache_update_metadata, icache_update_size, insert_page,
    invalidate_inode, read_page, write_page, CachedInode, DentryLookupResult, PageCacheEntry,
    INODE_CACHE_CAPACITY, PAGE_CACHE_CAPACITY, PAGE_SIZE,
};
pub use dev::char::{get_dev_entry, read_dev_node, write_dev_node, DEV_ENTRIES};
pub use elf::loader::{execute_user_mode, load_elf};
pub use elf::types::{ElfHeader, ProgramHeader, PT_LOAD};
pub use ext4::inode::{read_inode, validate_inode_num};
pub use ext4::superblock::{init as ext4_init, Ext4Superblock, EXT4_SUPER_MAGIC, MOUNTED_EXT4};
pub use fat::cluster::{alloc_cluster, fat_next_cluster, free_cluster_chain};
pub use fat::dir::{
    change_directory, create_dir, create_directory_entry, create_directory_entry_with_name,
    find_matches, get_dir_cluster, get_rtc_fat_time_date, init_dir_cluster, is_dir_empty,
    lfn_checksum, list_files, list_files_in_dir, ParsedDirectoryEntry,
};
pub use fat::file::{
    append_file_content, cat_file, create_file as fat_create_file,
    read_file_content as fat_read_file_content, remove_entry as fat_remove_entry,
    write_file_content as fat_write_file_content,
};
pub use fat::path::{filename_to_8_3, find_entry, format_filename, resolve_path, sanitize_path};
pub use fat::table::{
    clear_cache, flush_dirty_sectors, get_sector_cache_stats, read_sector as fat_read_sector,
    write_sector as fat_write_sector,
};
pub use fat::types::{DirectoryEntry, Fat16Volume, FoundEntry, LfnAccumulator, LfnEntry};
pub use fat::volume::{
    cluster_to_sector, init as fat_init, print_disk_info, CURRENT_DIR_CLUSTER, VOLUME,
};
pub use lock::flock::{
    acquire_lock, release_all_locks_for_task, release_lock, FileLock, FILE_LOCKS, MAX_FILE_LOCKS,
};
pub use lvm::volume::{
    create_lv_named, create_vg_named, get_lvm_stats, get_raid_arrays, get_raid_stats,
    get_vol_groups, sync_raid_array, sys_raid_lvm, LogicalVolume, PhysicalVolume, RaidArray,
    VolumeGroup, LVM_CMD_CREATE_LV, LVM_CMD_CREATE_VG, LVM_CMD_INFO, LVM_CMD_RAID_STATUS,
    LVM_CMD_RAID_SYNC,
};
pub use proc::{
    get_pid_dir_entry, get_proc_entry, is_proc_dir, read_proc_file, read_task_maps,
    register_cgroup_hook, register_extended_task_hooks, register_task_hooks,
    register_task_maps_hook, register_waitqueue_hook, register_workqueues_hook, task_exists,
    PID_DIR_ENTRIES, PROC_ENTRIES,
};
pub use tar::reader::{
    cat_file as tar_cat_file, exists as tar_exists, init as tar_init, list_files as tar_list_files,
    read_file_content as tar_read_file_content,
};
pub use vfs::ops::{
    check_access, create_dir as vfs_create_dir, create_file, create_link, exists, get_file_size,
    get_link_count, get_metadata, is_dir, read_file, read_file_offset, remove_entry,
    request_firmware, set_ownership, set_permissions, write_file, write_file_offset, R_OK, W_OK,
    X_OK,
};
pub use vfs::path::{resolve_alias_path, route_path};
pub use vfs::types::{FilesystemType, VirtualDirEntry};

#[cfg(test)]
mod tests;
