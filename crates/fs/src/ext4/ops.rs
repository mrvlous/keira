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

//! High-level VFS operations and [kflushd] writeback integration for Read-Write EXT4.

use crate::cache::{
    find_page_index, insert_page_with_wb, invalidate_inode, read_page, write_page_with_wb,
    EXT4_CACHE_DEV_ID, PAGE_SIZE,
};
use crate::ext4::bitmap::{alloc_inode, free_inode};
use crate::ext4::dir::{
    disk_add_dir_entry, disk_get_dir_entry, disk_lookup_in_dir, disk_lookup_path,
    disk_remove_dir_entry, split_parent_and_name, Ext4DirTuple, EXT4_FT_DIR, EXT4_FT_REG_FILE,
    EXT4_FT_SYMLINK,
};
use crate::ext4::inode::{
    alloc_and_map_block_disk, free_all_extents_disk, init_inode_extent_header,
    map_existing_block_disk, read_inode_disk, resolve_logical_block_disk, write_inode_disk,
    Ext4Inode, EXT4_EXTENTS_FL, EXT4_S_IFDIR, EXT4_S_IFREG,
};
use crate::ext4::superblock::{
    acquire_scratch_block, active_ext4_device, get_ext4_superblock, is_disk_mounted, read_block_4k,
    sync_superblock, write_block_4k,
};
use keira_core::sync::{IrqSpinLock, LockRank};

/// Lock serializing EXT4 metadata, extent and [kflushd] writeback operations.
pub static EXT4_LOCK: IrqSpinLock = IrqSpinLock::with_rank(LockRank::Vfs);

/// Number of ordered data-before-metadata barrier flushes executed by EXT4 writeback.
static EXT4_BARRIER_FLUSHES: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// Returns the count of ordered data-before-metadata barrier flushes performed by EXT4.
pub fn get_ext4_barrier_flushes() -> u64 {
    EXT4_BARRIER_FLUSHES.load(core::sync::atomic::Ordering::Relaxed) as u64
}

/// Issues a device cache flush after data blocks have been written and before metadata that
/// references those blocks is published.
fn ordered_data_barrier() -> Result<(), &'static str> {
    if let Some(dev) = active_ext4_device() {
        dev.flush()?;
    }
    EXT4_BARRIER_FLUSHES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    Ok(())
}

fn ensure_ready() -> Result<(), &'static str> {
    if !is_disk_mounted() {
        let _ = crate::ext4::superblock::init();
    }
    if !is_disk_mounted() {
        return Err("EXT4: No physical EXT4 block device mounted");
    }
    Ok(())
}

/// Check whether `path` exists in the mounted EXT4 filesystem.
pub fn ext4_exists(path: &str) -> bool {
    let _guard = EXT4_LOCK.lock();
    if ensure_ready().is_err() {
        return false;
    }
    disk_lookup_path(path).is_ok()
}

/// Check whether `path` is a directory in the mounted EXT4 filesystem.
pub fn ext4_is_dir(path: &str) -> bool {
    let _guard = EXT4_LOCK.lock();
    let clean = path.trim_matches('/');
    if ensure_ready().is_err() {
        return clean.is_empty();
    }
    match disk_lookup_path(clean) {
        Ok((_, _, inode)) => inode.is_dir(),
        Err(_) => false,
    }
}

/// Query file size in bytes for `path` in the mounted EXT4 filesystem.
pub fn ext4_get_file_size(path: &str) -> Result<usize, &'static str> {
    let _guard = EXT4_LOCK.lock();
    ensure_ready()?;
    let (_, _, inode) = disk_lookup_path(path)?;
    Ok(inode.file_size() as usize)
}

fn ext4_create_file_locked(path: &str) -> Result<(), &'static str> {
    ensure_ready()?;
    if disk_lookup_path(path).is_ok() {
        return Err("EXT4: File already exists");
    }
    let (parent_path, name) = split_parent_and_name(path)?;
    let (_, parent_ino, _) = disk_lookup_path(parent_path)?;

    let child_ino = alloc_inode(false)?;
    let mut child = Ext4Inode {
        i_mode: EXT4_S_IFREG | 0o644,
        i_size_lo: 0,
        i_links_count: 1,
        i_blocks_lo: 0,
        i_flags: EXT4_EXTENTS_FL,
        ..Default::default()
    };
    init_inode_extent_header(&mut child);
    write_inode_disk(child_ino, &child)?;

    if let Err(e) = disk_add_dir_entry(parent_ino, child_ino, EXT4_FT_REG_FILE, name) {
        let _ = free_inode(child_ino, false);
        return Err(e);
    }
    Ok(())
}

/// Create a regular empty file at `path` inside the mounted EXT4 filesystem.
pub fn ext4_create_file(path: &str) -> Result<(), &'static str> {
    let _guard = EXT4_LOCK.lock();
    ext4_create_file_locked(path)
}

/// Create a directory at `path` with `.` and `..` entries inside the mounted EXT4 filesystem.
pub fn ext4_create_dir(path: &str) -> Result<(), &'static str> {
    let _guard = EXT4_LOCK.lock();
    ensure_ready()?;
    if disk_lookup_path(path).is_ok() {
        return Err("EXT4: Directory already exists");
    }
    let (parent_path, name) = split_parent_and_name(path)?;
    let (_, parent_ino, _) = disk_lookup_path(parent_path)?;

    let child_ino = alloc_inode(true)?;
    let mut child = Ext4Inode {
        i_mode: EXT4_S_IFDIR | 0o755,
        i_size_lo: 4096,
        i_links_count: 2,
        i_blocks_lo: 0,
        i_flags: EXT4_EXTENTS_FL,
        ..Default::default()
    };
    init_inode_extent_header(&mut child);
    let dir_phys = alloc_and_map_block_disk(child_ino, &mut child, 0)?;

    let mut blk = acquire_scratch_block()?;
    blk[0..4].copy_from_slice(&child_ino.to_le_bytes());
    blk[4..6].copy_from_slice(&12u16.to_le_bytes());
    blk[6] = 1;
    blk[7] = EXT4_FT_DIR;
    blk[8] = b'.';

    blk[12..16].copy_from_slice(&parent_ino.to_le_bytes());
    blk[16..18].copy_from_slice(&4084u16.to_le_bytes());
    blk[18] = 2;
    blk[19] = EXT4_FT_DIR;
    blk[20] = b'.';
    blk[21] = b'.';
    write_block_4k(dir_phys, &blk)?;

    if let Err(e) = disk_add_dir_entry(parent_ino, child_ino, EXT4_FT_DIR, name) {
        let _ = free_all_extents_disk(&mut child);
        let _ = free_inode(child_ino, true);
        return Err(e);
    }

    let mut parent_inode = read_inode_disk(parent_ino)?;
    parent_inode.i_links_count = parent_inode.i_links_count.saturating_add(1);
    write_inode_disk(parent_ino, &parent_inode)
}

/// Create a hard link at `new_path` referring to the same EXT4 inode as `old_path`.
pub fn ext4_link(old_path: &str, new_path: &str) -> Result<(), &'static str> {
    let _guard = EXT4_LOCK.lock();
    ensure_ready()?;
    let old_trimmed = old_path.trim_matches('/');
    let new_trimmed = new_path.trim_matches('/');
    if old_trimmed.is_empty() || new_trimmed.is_empty() {
        return Err("EXT4: Invalid hard link path");
    }
    let (_, old_ino, mut old_inode) = disk_lookup_path(old_path)?;
    if old_inode.is_dir() {
        return Err("EXT4: Hard links to directories are not permitted");
    }
    if disk_lookup_path(new_path).is_ok() {
        return Err("EXT4: File already exists");
    }
    let file_type = if old_inode.is_regular_file() {
        EXT4_FT_REG_FILE
    } else if old_inode.is_symlink() {
        EXT4_FT_SYMLINK
    } else {
        return Err("EXT4: Unsupported inode type for hard link");
    };
    let (parent_path, name) = split_parent_and_name(new_path)?;
    let (_, parent_ino, parent_inode) = disk_lookup_path(parent_path)?;
    if !parent_inode.is_dir() {
        return Err("EXT4: Parent is not a directory");
    }
    disk_add_dir_entry(parent_ino, old_ino, file_type, name)?;
    old_inode.i_links_count = old_inode.i_links_count.saturating_add(1);
    write_inode_disk(old_ino, &old_inode)?;
    crate::cache::dcache_invalidate(new_path);
    Ok(())
}

/// Return the on-disk hard link count for EXT4 path `path`.
pub fn ext4_get_link_count(path: &str) -> Result<u32, &'static str> {
    let _guard = EXT4_LOCK.lock();
    ensure_ready()?;
    let (_, _, inode) = disk_lookup_path(path)?;
    Ok(inode.i_links_count as u32)
}

/// Unlink a regular file or empty directory at `path` and reclaim its extents and inode.
pub fn ext4_remove_entry(path: &str) -> Result<(), &'static str> {
    let _guard = EXT4_LOCK.lock();
    ensure_ready()?;
    let trimmed = path.trim_matches('/');
    if trimmed.is_empty() {
        return Err("EXT4: Cannot remove root directory");
    }
    let (_, target_ino, mut target_inode) = disk_lookup_path(path)?;
    let is_dir = target_inode.is_dir();

    if is_dir {
        let mut idx = 0usize;
        let mut child_count = 0usize;
        while let Some((_, _, nbuf, nlen)) = disk_get_dir_entry(target_ino, idx)? {
            if let Ok(name) = core::str::from_utf8(&nbuf[..nlen]) {
                if name != "." && name != ".." {
                    child_count += 1;
                    break;
                }
            }
            idx += 1;
        }
        if child_count > 0 {
            return Err("EXT4: Directory not empty");
        }
    }

    let (parent_path, name) = split_parent_and_name(path)?;
    let (_, parent_ino, _) = disk_lookup_path(parent_path)?;

    disk_remove_dir_entry(parent_ino, name)?;

    if is_dir {
        let mut parent_inode = read_inode_disk(parent_ino)?;
        parent_inode.i_links_count = parent_inode.i_links_count.saturating_sub(1);
        let _ = write_inode_disk(parent_ino, &parent_inode);
    }

    target_inode.i_links_count = target_inode.i_links_count.saturating_sub(1);
    if target_inode.i_links_count == 0 || is_dir {
        // SAFETY: `EXT4_LOCK` serializes EXT4 ops while `invalidate_inode` locks `PAGE_CACHE_LOCK`.
        unsafe {
            invalidate_inode(EXT4_CACHE_DEV_ID, target_ino);
        }
        free_all_extents_disk(&mut target_inode)?;
        target_inode.i_dtime = 1700000000;
        let _ = write_inode_disk(target_ino, &target_inode);
        free_inode(target_ino, is_dir)?;
    } else {
        let _ = write_inode_disk(target_ino, &target_inode);
    }

    Ok(())
}

/// Read up to `buf.len()` bytes from EXT4 file `path` starting at `offset` via page cache.
pub fn ext4_read_file_offset(
    path: &str,
    offset: u64,
    buf: &mut [u8],
) -> Result<usize, &'static str> {
    let _guard = EXT4_LOCK.lock();
    ensure_ready()?;
    let (_, ino, inode) = disk_lookup_path(path)?;
    if !inode.is_regular_file() {
        return Err("EXT4: Target is not a regular file");
    }

    let file_size = inode.file_size();
    if offset >= file_size || buf.is_empty() {
        return Ok(0);
    }

    let total_to_read = core::cmp::min(buf.len() as u64, file_size - offset) as usize;
    let mut read_done = 0usize;
    let mut blk_buf = acquire_scratch_block()?;

    while read_done < total_to_read {
        let pos = offset.saturating_add(read_done as u64);
        let page_idx = u32::try_from(pos / PAGE_SIZE as u64)
            .map_err(|_| "EXT4: Read offset exceeds 32-bit block index")?;
        let page_off = (pos % PAGE_SIZE as u64) as usize;
        let chunk = core::cmp::min(PAGE_SIZE - page_off, total_to_read - read_done);

        // SAFETY: `EXT4_LOCK` serializes EXT4 ops and helpers lock `PAGE_CACHE_LOCK`.
        unsafe {
            if find_page_index(EXT4_CACHE_DEV_ID, ino, page_idx).is_none() {
                blk_buf.fill(0);
                if let Some(phys) = resolve_logical_block_disk(&inode, page_idx)? {
                    read_block_4k(phys, &mut blk_buf)?;
                }
                let page_valid = core::cmp::min(
                    PAGE_SIZE as u64,
                    file_size.saturating_sub((page_idx as u64) * (PAGE_SIZE as u64)),
                ) as usize;
                let _ = insert_page_with_wb(
                    EXT4_CACHE_DEV_ID,
                    ino,
                    page_idx,
                    &blk_buf[..page_valid.max(page_off + chunk).min(PAGE_SIZE)],
                    false,
                    writeback_page_locked,
                );
            }

            if let Some(n) = read_page(
                EXT4_CACHE_DEV_ID,
                ino,
                page_idx,
                page_off,
                &mut buf[read_done..read_done + chunk],
            ) {
                if n == 0 {
                    buf[read_done..read_done + chunk].fill(0);
                }
            }
        }

        read_done += chunk;
    }

    Ok(read_done)
}

/// Read file `path` from byte 0 into `buf`.
pub fn ext4_read_file(path: &str, buf: &mut [u8]) -> Result<usize, &'static str> {
    ext4_read_file_offset(path, 0, buf)
}

/// Write `content` at `offset` into EXT4 file `path` staging dirty pages in unified cache.
fn ext4_write_file_offset_locked(
    path: &str,
    offset: u64,
    content: &[u8],
) -> Result<usize, &'static str> {
    ensure_ready()?;
    if disk_lookup_path(path).is_err() {
        ext4_create_file_locked(path)?;
    }

    let (_, ino, mut inode) = disk_lookup_path(path)?;
    if !inode.is_regular_file() {
        return Err("EXT4: Target is not a regular file");
    }

    let mut written = 0usize;
    let mut blk_buf = acquire_scratch_block()?;

    while written < content.len() {
        let pos = offset
            .checked_add(written as u64)
            .ok_or("EXT4: Write offset arithmetic overflow")?;
        let page_idx = u32::try_from(pos / PAGE_SIZE as u64)
            .map_err(|_| "EXT4: Write offset exceeds 32-bit block index")?;
        let page_off = (pos % PAGE_SIZE as u64) as usize;
        let chunk = core::cmp::min(PAGE_SIZE - page_off, content.len() - written);

        // SAFETY: Callers hold `EXT4_LOCK` and helpers lock `PAGE_CACHE_LOCK`.
        unsafe {
            if find_page_index(EXT4_CACHE_DEV_ID, ino, page_idx).is_none()
                && (page_off > 0 || chunk < PAGE_SIZE)
            {
                if let Some(phys) = resolve_logical_block_disk(&inode, page_idx)? {
                    read_block_4k(phys, &mut blk_buf)?;
                    let cur_valid = core::cmp::min(
                        PAGE_SIZE as u64,
                        inode
                            .file_size()
                            .saturating_sub((page_idx as u64) * (PAGE_SIZE as u64)),
                    ) as usize;
                    let _ = insert_page_with_wb(
                        EXT4_CACHE_DEV_ID,
                        ino,
                        page_idx,
                        &blk_buf[..cur_valid],
                        false,
                        writeback_page_locked,
                    );
                }
            }

            let _ = write_page_with_wb(
                EXT4_CACHE_DEV_ID,
                ino,
                page_idx,
                page_off,
                &content[written..written + chunk],
                writeback_page_locked,
            )?;
        }

        written += chunk;
    }

    let new_end = offset.saturating_add(written as u64);
    if new_end > inode.file_size() {
        inode.i_size_lo = (new_end & 0xFFFF_FFFF) as u32;
        inode.i_size_high = ((new_end >> 32) & 0xFFFF_FFFF) as u32;
        write_inode_disk(ino, &inode)?;
    }

    Ok(written)
}

/// Write `content` to EXT4 regular file `path` at byte `offset` through unified page cache.
pub fn ext4_write_file_offset(
    path: &str,
    offset: u64,
    content: &[u8],
) -> Result<usize, &'static str> {
    let _guard = EXT4_LOCK.lock();
    ext4_write_file_offset_locked(path, offset, content)
}

/// Truncate or overwrite EXT4 regular file `path` with `content` via dirty page cache.
pub fn ext4_write_file(path: &str, content: &[u8]) -> Result<usize, &'static str> {
    let _guard = EXT4_LOCK.lock();
    ensure_ready()?;
    if disk_lookup_path(path).is_err() {
        ext4_create_file_locked(path)?;
    } else {
        let (_, ino, mut inode) = disk_lookup_path(path)?;
        if !inode.is_regular_file() {
            return Err("EXT4: Target is not a regular file");
        }
        if inode.file_size() > content.len() as u64 {
            // SAFETY: `EXT4_LOCK` is held and `invalidate_inode` locks `PAGE_CACHE_LOCK`.
            unsafe {
                invalidate_inode(EXT4_CACHE_DEV_ID, ino);
            }
            free_all_extents_disk(&mut inode)?;
            inode.i_size_lo = 0;
            inode.i_size_high = 0;
            write_inode_disk(ino, &inode)?;
        }
    }

    let written = ext4_write_file_offset_locked(path, 0, content)?;
    let (_, ino, mut inode) = disk_lookup_path(path)?;
    if inode.file_size() != content.len() as u64 {
        inode.i_size_lo = (content.len() as u64 & 0xFFFF_FFFF) as u32;
        inode.i_size_high = ((content.len() as u64 >> 32) & 0xFFFF_FFFF) as u32;
        write_inode_disk(ino, &inode)?;
    }
    Ok(written)
}

fn writeback_page_locked(inode_num: u32, page_index: u32, data: &[u8]) -> Result<(), &'static str> {
    ensure_ready()?;
    let mut inode = read_inode_disk(inode_num)?;
    if inode.i_links_count == 0 || !inode.is_regular_file() {
        return Err("EXT4: Inode unlinked or not regular file");
    }

    let copy_len = data.len().min(4096);
    let existing_phys = resolve_logical_block_disk(&inode, page_index)?;
    let (phys_block, newly_allocated) = match existing_phys {
        Some(p) => (p, false),
        None => (crate::ext4::bitmap::alloc_data_block()?, true),
    };

    let write_result = if copy_len == 4096 {
        <&[u8; 4096]>::try_from(&data[..4096])
            .map_err(|_| "EXT4: Page buffer size mismatch")
            .and_then(|exact_blk| write_block_4k(phys_block, exact_blk))
    } else {
        let mut blk_buf = acquire_scratch_block()?;
        blk_buf[..copy_len].copy_from_slice(&data[..copy_len]);
        write_block_4k(phys_block, &blk_buf)
    };
    if let Err(e) = write_result {
        if newly_allocated {
            let _ = crate::ext4::bitmap::free_data_block(phys_block);
        }
        return Err(e);
    }

    // Ordered writeback: data block must reach stable storage before any metadata references it.
    if let Err(e) = ordered_data_barrier() {
        if newly_allocated {
            let _ = crate::ext4::bitmap::free_data_block(phys_block);
        }
        return Err(e);
    }

    if newly_allocated {
        if let Err(e) = map_existing_block_disk(inode_num, &mut inode, page_index, phys_block) {
            let _ = crate::ext4::bitmap::free_data_block(phys_block);
            return Err(e);
        }
    }

    let end_byte = ((page_index as u64) * 4096).saturating_add(copy_len as u64);
    if end_byte > inode.file_size() {
        inode.i_size_lo = (end_byte & 0xFFFF_FFFF) as u32;
        inode.i_size_high = ((end_byte >> 32) & 0xFFFF_FFFF) as u32;
        write_inode_disk(inode_num, &inode)?;
    }

    Ok(())
}

/// Flush one dirty 4 KiB page from page cache back onto physical EXT4 disk blocks.
pub fn writeback_page(inode_num: u32, page_index: u32, data: &[u8]) -> Result<(), &'static str> {
    let _guard = EXT4_LOCK.lock();
    writeback_page_locked(inode_num, page_index, data)
}

/// Synchronize dirty EXT4 superblock metadata and flush underlying storage device caches.
pub fn sync_filesystem() -> Result<(), &'static str> {
    let _guard = EXT4_LOCK.lock();
    sync_superblock()
}

/// Retrieve `(inode_num, d_type, name_buf, name_len)` for directory `path` entry `index`.
pub fn ext4_get_dir_entry_by_path(
    path: &str,
    index: usize,
) -> Result<Option<Ext4DirTuple>, &'static str> {
    let _guard = EXT4_LOCK.lock();
    ensure_ready()?;
    let (_, dir_ino, _) = disk_lookup_path(path)?;
    disk_get_dir_entry(dir_ino, index)
}

/// Verify whether directory `path` contains a child entry named `child` on disk.
pub fn ext4_dir_has_child(path: &str, child: &str) -> bool {
    let _guard = EXT4_LOCK.lock();
    if ensure_ready().is_err() {
        return false;
    }
    if let Ok((_, dir_ino, _)) = disk_lookup_path(path) {
        return disk_lookup_in_dir(dir_ino, child).ok().flatten().is_some();
    }
    false
}

/// Return `(block_size, total_blocks, free_blocks)` telemetry for mounted EXT4 volume.
pub fn ext4_statfs() -> (u64, u64, u64) {
    let _guard = EXT4_LOCK.lock();
    if let Some(sb) = get_ext4_superblock() {
        (
            sb.block_size() as u64,
            sb.blocks_count_lo as u64,
            sb.free_blocks_count_lo as u64,
        )
    } else {
        (4096, 0, 0)
    }
}
