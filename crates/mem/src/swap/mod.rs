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

//! Anonymous physical memory swap space pager and partition slot manager.
//!
//! Subdivided into specialized pager modules for partition management and slot allocation.

pub mod pager;

pub use pager::{
    alloc_swap_slot, clear_swap_backend, free_swap_slot, has_backend, is_active, read_swap_page,
    register_swap_backend, swap_stats, swapoff, swapon, sys_swapoff, sys_swapon, write_swap_page,
    SwapReadHook, SwapStats, SwapWriteHook, MAX_SWAP_SLOTS, SWAP_BITMAP_WORDS, SWAP_MAGIC_V1,
};

#[cfg(test)]
mod tests;
