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

//! FAT file operations, reading and writing.

pub mod ops {
    use crate::fat::cluster::free_cluster_chain;
    use crate::fat::dir::{create_directory_entry_with_name, is_dir_empty};
    use crate::fat::path::{filename_to_8_3, find_entry, resolve_path};
    use crate::fat::table::{read_sector, write_sector};
    use crate::fat::types::DirectoryEntry;
    use crate::fat::volume::VOLUME;

    /// Creates an empty regular file at `filename` on the FAT16 volume.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to `VOLUME`, `CURRENT_DIR_CLUSTER`, the global FAT
    /// sector cache and the mounted block device.
    pub unsafe fn create_file(filename: &str) -> Result<(), &'static str> {
        let vol_ptr = &raw const VOLUME;
        let vol = (*vol_ptr)
            .as_ref()
            .ok_or("FAT16 filesystem is not initialized")?;

        let (dir_cluster, name) = resolve_path(filename)?;
        let name_8_3 = filename_to_8_3(name)?;
        if find_entry(name, dir_cluster).is_ok() {
            return Err("File or directory already exists");
        }

        create_directory_entry_with_name(name_8_3, name, 0x00, 0, 0, dir_cluster, vol)?;
        Ok(())
    }

    /// Deletes a file or empty directory entry at `name` and frees its cluster chain.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to `VOLUME`, `CURRENT_DIR_CLUSTER`, the global FAT
    /// sector cache and the mounted block device.
    pub unsafe fn remove_entry(name: &str) -> Result<(), &'static str> {
        let vol_ptr = &raw const VOLUME;
        let vol = (*vol_ptr)
            .as_ref()
            .ok_or("FAT16 filesystem is not initialized")?;

        let (dir_cluster, filename) = resolve_path(name)?;
        let found = find_entry(filename, dir_cluster)?;
        let is_dir = (found.entry.attr & 0x10) != 0;
        let start_cluster = found.entry.first_cluster_lo;

        if is_dir {
            if filename == "." || filename == ".." {
                return Err("Cannot delete . or ..");
            }
            if !is_dir_empty(start_cluster, vol)? {
                return Err("Directory is not empty");
            }
        }

        if start_cluster >= 2 {
            free_cluster_chain(start_cluster, vol)?;
        }

        let mut sector_data = [0u8; 512];
        read_sector(found.sector, &mut sector_data)?;
        let entries = sector_data.as_mut_ptr() as *mut DirectoryEntry;
        let entry = &mut *entries.add(found.index);
        entry.name[0] = 0xE5;

        let mut idx = found.index;
        while idx > 0 {
            idx -= 1;
            let prev_entry = &mut *entries.add(idx);
            if (prev_entry.attr & 0x0F) == 0x0F {
                prev_entry.name[0] = 0xE5;
            } else {
                break;
            }
        }

        write_sector(found.sector, &sector_data)?;
        if start_cluster >= 2 {
            crate::cache::invalidate_inode(0, start_cluster as u32);
        }
        Ok(())
    }
}

pub mod read {
    use crate::fat::cluster::fat_next_cluster;
    use crate::fat::path::{find_entry, resolve_path};
    use crate::fat::table::read_sector;
    use crate::fat::volume::{cluster_to_sector, VOLUME};
    use keira_io::vga;

    /// Reads a file from the FAT16 volume and prints its contents to the VGA console.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to `VOLUME`, `CURRENT_DIR_CLUSTER` and the global FAT
    /// sector cache while reading file clusters.
    pub unsafe fn cat_file(filename: &str) {
        let vol_ptr = &raw const VOLUME;
        let vol = match (*vol_ptr).as_ref() {
            Some(v) => v,
            None => {
                vga::print_str("Error: FAT16 filesystem is not initialized.\n");
                return;
            }
        };

        let (dir_cluster, name) = match resolve_path(filename) {
            Ok(res) => res,
            Err(e) => {
                vga::print_str("Error: ");
                vga::print_str(e);
                vga::print_str("\n");
                return;
            }
        };

        let found = match find_entry(name, dir_cluster) {
            Ok(f) => f,
            Err(_) => {
                vga::print_str("Error: File not found: ");
                vga::print_str(filename);
                vga::print_str("\n");
                return;
            }
        };

        if (found.entry.attr & 0x10) != 0 {
            vga::print_str("Error: Cannot cat a directory.\n");
            return;
        }

        let entry = found.entry;
        let mut size_left = entry.file_size;
        let mut current_cluster = entry.first_cluster_lo;
        let mut cluster_data = [0u8; 512];

        vga::set_color(vga::Color::White, vga::Color::Black);

        while (2..0xFFF8).contains(&current_cluster) {
            let first_sector = cluster_to_sector(current_cluster, vol);

            for s in 0..vol.sectors_per_cluster as u32 {
                if size_left == 0 {
                    break;
                }

                if read_sector(first_sector + s, &mut cluster_data).is_err() {
                    vga::print_str("\nError reading file content sector.\n");
                    return;
                }

                let read_len = if size_left > 512 { 512 } else { size_left };
                let slice = &cluster_data[..read_len as usize];
                if let Ok(s_str) = core::str::from_utf8(slice) {
                    vga::print_str(s_str);
                } else {
                    for &b in slice {
                        if (32..=126).contains(&b) {
                            let c_buf = [b];
                            if let Ok(cs) = core::str::from_utf8(&c_buf) {
                                vga::print_str(cs);
                            }
                        } else if b == 10 || b == 13 {
                            vga::print_str("\n");
                        } else {
                            vga::print_str(".");
                        }
                    }
                }

                size_left -= read_len;
            }

            if size_left == 0 {
                break;
            }

            match fat_next_cluster(current_cluster, vol) {
                Ok(next) => current_cluster = next,
                Err(_) => {
                    vga::print_str("\nError reading next cluster from FAT.\n");
                    return;
                }
            }
        }

        vga::print_str("\n");
        vga::set_color(vga::Color::LightGrey, vga::Color::Black);
    }

    /// Reads up to `buffer.len()` bytes from `filename` starting at byte offset 0.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to `VOLUME`, `CURRENT_DIR_CLUSTER` and the global FAT
    /// sector cache while reading the file.
    pub unsafe fn read_file_content(
        filename: &str,
        buffer: &mut [u8],
    ) -> Result<usize, &'static str> {
        let vol_ptr = &raw const VOLUME;
        let vol = match (*vol_ptr).as_ref() {
            Some(v) => v,
            None => return Err("FAT16 filesystem is not initialized"),
        };

        let (dir_cluster, name) = resolve_path(filename)?;
        let found = find_entry(name, dir_cluster)?;
        if (found.entry.attr & 0x10) != 0 {
            return Err("Cannot read content of a directory");
        }
        let entry = found.entry;

        let mut size_left = entry.file_size as usize;
        if size_left > buffer.len() {
            size_left = buffer.len();
        }

        let mut current_cluster = entry.first_cluster_lo;
        let mut cluster_data = [0u8; 512];
        let mut bytes_read = 0;
        let mut hops = 0usize;

        while (2..0xFFF8).contains(&current_cluster) && size_left > 0 && hops < 65525 {
            hops += 1;
            let first_sector = cluster_to_sector(current_cluster, vol);

            for s in 0..vol.sectors_per_cluster as u32 {
                if size_left == 0 {
                    break;
                }
                read_sector(first_sector + s, &mut cluster_data)?;
                let read_len = if size_left > 512 { 512 } else { size_left };
                buffer[bytes_read..bytes_read + read_len]
                    .copy_from_slice(&cluster_data[..read_len]);
                bytes_read += read_len;
                size_left -= read_len;
            }

            if size_left == 0 {
                break;
            }

            current_cluster = fat_next_cluster(current_cluster, vol)?;
        }

        Ok(bytes_read)
    }

    /// Returns the recorded size in bytes of regular file `filename`.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to `VOLUME`, `CURRENT_DIR_CLUSTER` and the global FAT
    /// sector cache during path resolution.
    pub unsafe fn get_file_size(filename: &str) -> Result<usize, &'static str> {
        let (dir_cluster, name) = resolve_path(filename)?;
        let found = find_entry(name, dir_cluster)?;
        if (found.entry.attr & 0x10) != 0 {
            return Err("Path is a directory");
        }
        Ok(found.entry.file_size as usize)
    }

    /// Reads bytes from `filename` at `offset` into `buffer`, checking the page cache first.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to `VOLUME`, `CURRENT_DIR_CLUSTER`, the global FAT
    /// sector cache and the unified page cache. If `VOLUME` is initialized, `sectors_per_cluster`
    /// must be non-zero.
    pub unsafe fn read_file_offset(
        filename: &str,
        offset: u64,
        buffer: &mut [u8],
    ) -> Result<usize, &'static str> {
        let vol_ptr = &raw const VOLUME;
        let vol = match (*vol_ptr).as_ref() {
            Some(v) => v,
            None => return Err("FAT16 filesystem is not initialized"),
        };

        let (dir_cluster, name) = resolve_path(filename)?;
        let found = find_entry(name, dir_cluster)?;
        if (found.entry.attr & 0x10) != 0 {
            return Err("Cannot read content of a directory");
        }
        let entry = found.entry;

        let file_size = entry.file_size as u64;
        if offset >= file_size {
            return Ok(0);
        }

        let mut size_left = (file_size - offset) as usize;
        if size_left > buffer.len() {
            size_left = buffer.len();
        }

        let cluster_size = vol.sectors_per_cluster as u64 * 512;
        let mut cluster_skip = offset / cluster_size;
        let mut current_cluster = entry.first_cluster_lo;

        let mut hops = 0usize;
        while cluster_skip > 0 && (2..0xFFF8).contains(&current_cluster) && hops < 65525 {
            hops += 1;
            current_cluster = fat_next_cluster(current_cluster, vol)?;
            cluster_skip -= 1;
        }

        if !(2..0xFFF8).contains(&current_cluster) {
            return Ok(0);
        }

        let inode = entry.first_cluster_lo as u32;
        let page_index = (offset / 4096) as u32;
        let page_offset = (offset % 4096) as usize;

        if let Some(cached_bytes) =
            crate::cache::read_page(0, inode, page_index, page_offset, buffer)
        {
            if cached_bytes > 0 {
                return Ok(cached_bytes);
            }
        }

        let mut intra_cluster_offset = (offset % cluster_size) as usize;
        let mut cluster_data = [0u8; 512];
        let mut bytes_read = 0;

        while (2..0xFFF8).contains(&current_cluster) && size_left > 0 {
            let first_sector = cluster_to_sector(current_cluster, vol);
            let sector_start = (intra_cluster_offset / 512) as u32;
            let mut intra_sector_offset = intra_cluster_offset % 512;

            for s in sector_start..vol.sectors_per_cluster as u32 {
                if size_left == 0 {
                    break;
                }
                read_sector(first_sector + s, &mut cluster_data)?;
                let avail = 512 - intra_sector_offset;
                let read_len = if size_left > avail { avail } else { size_left };
                buffer[bytes_read..bytes_read + read_len].copy_from_slice(
                    &cluster_data[intra_sector_offset..intra_sector_offset + read_len],
                );
                bytes_read += read_len;
                size_left -= read_len;
                intra_sector_offset = 0;
            }

            intra_cluster_offset = 0;
            if size_left == 0 {
                break;
            }

            current_cluster = fat_next_cluster(current_cluster, vol)?;
        }

        let page_expected_end = core::cmp::min(
            4096,
            file_size.saturating_sub(page_index as u64 * 4096) as usize,
        );
        if bytes_read > 0 && page_offset == 0 && bytes_read >= page_expected_end {
            crate::cache::insert_page(0, inode, page_index, &buffer[..page_expected_end], false);
        }

        Ok(bytes_read)
    }
}

pub mod write {
    use super::read::read_file_content;
    use crate::fat::cluster::{alloc_cluster, fat_next_cluster, free_cluster_chain};
    use crate::fat::path::{find_entry, resolve_path};
    use crate::fat::table::{read_sector, write_sector};
    use crate::fat::types::{DirectoryEntry, Fat16Volume};
    use crate::fat::volume::{cluster_to_sector, VOLUME};

    /// Links cluster `prev` to `next` across every FAT copy on `vol`.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to the global FAT sector cache and mounted block device.
    /// `vol` must describe valid FAT16 geometry and `prev` must address a valid entry inside the
    /// FAT tables.
    pub unsafe fn link_fat_clusters(
        prev: u16,
        next: u16,
        vol: &Fat16Volume,
    ) -> Result<(), &'static str> {
        let fat_offset = prev as u32 * 2;
        let s = fat_offset / 512;
        let offset = (fat_offset % 512) as usize;
        let sector = vol.fat_start_sector + s;

        let mut fat_sec = [0u8; 512];
        read_sector(sector, &mut fat_sec)?;
        fat_sec[offset] = (next & 0xFF) as u8;
        fat_sec[offset + 1] = ((next >> 8) & 0xFF) as u8;

        for f in 0..vol.num_fats {
            let fat_sec_idx = vol.fat_start_sector + (f as u32 * vol.sectors_per_fat as u32) + s;
            write_sector(fat_sec_idx, &fat_sec)?;
        }
        Ok(())
    }

    /// Replaces the entire contents of `filename` with `content` and updates its directory entry.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to `VOLUME`, `CURRENT_DIR_CLUSTER`, the global FAT
    /// sector cache, the unified page cache and the mounted block device. If `VOLUME` is
    /// initialized, `sectors_per_cluster` must be non-zero.
    pub unsafe fn write_file_content(filename: &str, content: &[u8]) -> Result<(), &'static str> {
        let vol_ptr = &raw const VOLUME;
        let vol = match (*vol_ptr).as_ref() {
            Some(v) => v,
            None => return Err("FAT16 filesystem is not initialized"),
        };

        let (dir_cluster, name) = resolve_path(filename)?;
        let found = find_entry(name, dir_cluster)?;
        if (found.entry.attr & 0x10) != 0 {
            return Err("Cannot write content to a directory");
        }

        let found_sector = found.sector;
        let found_entry_idx = found.index;
        let old_first_cluster = found.entry.first_cluster_lo;
        let mut sector_data = [0u8; 512];

        if old_first_cluster >= 2 {
            free_cluster_chain(old_first_cluster, vol)?;
            crate::cache::invalidate_inode(0, old_first_cluster as u32);
        }

        if content.is_empty() {
            read_sector(found_sector, &mut sector_data)?;
            let entries = sector_data.as_mut_ptr() as *mut DirectoryEntry;
            let entry = &mut *entries.add(found_entry_idx);
            entry.first_cluster_lo = 0;
            entry.file_size = 0;
            write_sector(found_sector, &sector_data)?;
            return Ok(());
        }

        let cluster_size_bytes = vol.sectors_per_cluster as usize * 512;
        let num_clusters = content.len().div_ceil(cluster_size_bytes);

        let mut first_cluster = 0u16;
        let mut last_cluster = 0u16;

        for _ in 0..num_clusters {
            let new_c = alloc_cluster(vol)?;
            if first_cluster == 0 {
                first_cluster = new_c;
            } else {
                let fat_offset = last_cluster as u32 * 2;
                let s = fat_offset / 512;
                let offset = (fat_offset % 512) as usize;
                let sector = vol.fat_start_sector + s;

                let mut fat_sec = [0u8; 512];
                read_sector(sector, &mut fat_sec)?;
                fat_sec[offset] = (new_c & 0xFF) as u8;
                fat_sec[offset + 1] = ((new_c >> 8) & 0xFF) as u8;

                for f in 0..vol.num_fats {
                    let fat_sec_idx =
                        vol.fat_start_sector + (f as u32 * vol.sectors_per_fat as u32) + s;
                    write_sector(fat_sec_idx, &fat_sec)?;
                }
            }
            last_cluster = new_c;
        }

        let mut content_offset = 0usize;
        let mut current_cluster = first_cluster;

        while (2..0xFFF8).contains(&current_cluster) {
            let first_sector = cluster_to_sector(current_cluster, vol);

            for s in 0..vol.sectors_per_cluster as u32 {
                let mut sector_buf = [0u8; 512];
                let size_left = content.len() - content_offset;
                if size_left == 0 {
                    break;
                }

                let write_len = if size_left > 512 { 512 } else { size_left };
                sector_buf[..write_len]
                    .copy_from_slice(&content[content_offset..content_offset + write_len]);
                content_offset += write_len;

                write_sector(first_sector + s, &sector_buf)?;
            }

            if content_offset >= content.len() {
                break;
            }

            current_cluster = fat_next_cluster(current_cluster, vol)?;
        }

        read_sector(found_sector, &mut sector_data)?;
        let entries = sector_data.as_mut_ptr() as *mut DirectoryEntry;
        let entry = &mut *entries.add(found_entry_idx);
        entry.first_cluster_lo = first_cluster;
        entry.file_size = content.len() as u32;
        write_sector(found_sector, &sector_data)?;

        if old_first_cluster != 0 {
            crate::cache::invalidate_inode(0, old_first_cluster as u32);
        }
        if first_cluster != 0 {
            crate::cache::invalidate_inode(0, first_cluster as u32);
        }

        Ok(())
    }

    /// Appends `content` to `filename` up to a combined maximum size of 4096 bytes.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to `VOLUME`, `CURRENT_DIR_CLUSTER`, the global FAT
    /// sector cache, the unified page cache and the mounted block device.
    pub unsafe fn append_file_content(
        filename: &str,
        content: &[u8],
    ) -> Result<usize, &'static str> {
        let mut buf = [0u8; 4096];
        let existing_len = read_file_content(filename, &mut buf).unwrap_or_default();

        if existing_len + content.len() > buf.len() {
            return Err("Combined content exceeds maximum buffer capacity (4KB)");
        }

        buf[existing_len..existing_len + content.len()].copy_from_slice(content);
        let total_len = existing_len + content.len();
        write_file_content(filename, &buf[..total_len])?;

        Ok(total_len)
    }

    /// Writes `content` to `filename` starting at `offset`, extending the cluster chain if needed.
    ///
    /// # Safety
    ///
    /// Caller must ensure exclusive access to `VOLUME`, `CURRENT_DIR_CLUSTER`, the global FAT
    /// sector cache and the mounted block device. If `VOLUME` is initialized, `sectors_per_cluster`
    /// must be non-zero.
    pub unsafe fn write_file_offset(
        filename: &str,
        offset: u64,
        content: &[u8],
    ) -> Result<usize, &'static str> {
        if content.is_empty() {
            return Ok(0);
        }

        let vol_ptr = &raw const VOLUME;
        let vol = match (*vol_ptr).as_ref() {
            Some(v) => v,
            None => return Err("FAT16 filesystem is not initialized"),
        };

        let (dir_cluster, name) = resolve_path(filename)?;
        let found = find_entry(name, dir_cluster)?;
        if (found.entry.attr & 0x10) != 0 {
            return Err("Cannot write content to a directory");
        }

        let old_first_cluster = found.entry.first_cluster_lo;
        let cluster_size_bytes = vol.sectors_per_cluster as u64 * 512;
        if offset.saturating_add(content.len() as u64) > u32::MAX as u64 {
            return Err("FAT16 offset exceeds maximum 32-bit file size");
        }
        let mut first_cluster = found.entry.first_cluster_lo;
        let mut current_cluster = first_cluster;

        if first_cluster < 2 {
            let new_c = alloc_cluster(vol)?;
            first_cluster = new_c;
            current_cluster = new_c;
        }

        let cluster_skip = offset / cluster_size_bytes;
        for _ in 0..cluster_skip {
            let next_c = fat_next_cluster(current_cluster, vol)?;
            if !(2..0xFFF8).contains(&next_c) {
                let new_c = alloc_cluster(vol)?;
                link_fat_clusters(current_cluster, new_c, vol)?;
                current_cluster = new_c;
            } else {
                current_cluster = next_c;
            }
        }

        let mut intra_cluster_offset = (offset % cluster_size_bytes) as usize;
        let mut content_offset = 0usize;

        while content_offset < content.len() {
            let first_sector = cluster_to_sector(current_cluster, vol);
            let sector_start = (intra_cluster_offset / 512) as u32;
            let mut intra_sector_offset = intra_cluster_offset % 512;

            for s in sector_start..vol.sectors_per_cluster as u32 {
                if content_offset >= content.len() {
                    break;
                }

                let mut sector_buf = [0u8; 512];
                read_sector(first_sector + s, &mut sector_buf)?;

                let avail = 512 - intra_sector_offset;
                let write_len = if (content.len() - content_offset) > avail {
                    avail
                } else {
                    content.len() - content_offset
                };

                sector_buf[intra_sector_offset..intra_sector_offset + write_len]
                    .copy_from_slice(&content[content_offset..content_offset + write_len]);
                content_offset += write_len;
                intra_sector_offset = 0;

                write_sector(first_sector + s, &sector_buf)?;
            }

            intra_cluster_offset = 0;
            if content_offset >= content.len() {
                break;
            }

            let next_c = fat_next_cluster(current_cluster, vol)?;
            if !(2..0xFFF8).contains(&next_c) {
                let new_c = alloc_cluster(vol)?;
                link_fat_clusters(current_cluster, new_c, vol)?;
                current_cluster = new_c;
            } else {
                current_cluster = next_c;
            }
        }

        let new_size =
            core::cmp::max(found.entry.file_size as u64, offset + content.len() as u64) as u32;
        if new_size != found.entry.file_size || first_cluster != found.entry.first_cluster_lo {
            let mut sector_data = [0u8; 512];
            read_sector(found.sector, &mut sector_data)?;
            let entries = sector_data.as_mut_ptr() as *mut DirectoryEntry;
            let entry = &mut *entries.add(found.index);
            entry.first_cluster_lo = first_cluster;
            entry.file_size = new_size;
            write_sector(found.sector, &sector_data)?;
        }

        if old_first_cluster >= 2 {
            crate::cache::invalidate_inode(0, old_first_cluster as u32);
        }
        if first_cluster >= 2 {
            crate::cache::invalidate_inode(0, first_cluster as u32);
        }

        Ok(content.len())
    }
}

pub use self::ops::*;
pub use self::read::*;
pub use self::write::*;
