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

//! VGA 80x25 text mode and framebuffer console driver with shadow text-cell diffing.

pub mod buffer {
    use keira_core::sync::IrqSpinLock;

    use crate::vga::color::{Color, PALETTE_RGB};
    use crate::vga::cursor::{
        vga_set_hardware_cursor, CURSOR_BLINK_STATE, CURSOR_X, CURSOR_Y, MOUSE_CURSOR_BODY,
        MOUSE_CURSOR_OUTLINE, MOUSE_VISIBLE, MOUSE_X, MOUSE_Y, SAVED_MOUSE_PIXELS,
    };
    use crate::vga::font::FONT_DATA;

    pub const MAX_SHADOW_COLS: usize = 512;
    pub const MAX_SHADOW_ROWS: usize = 144;
    const MAX_SHADOW_CELLS: usize = MAX_SHADOW_COLS * MAX_SHADOW_ROWS;

    pub static CONSOLE_LOCK: IrqSpinLock = IrqSpinLock::new();

    pub static mut TEXT_CURSOR_X: u16 = 0;

    pub static mut TEXT_CURSOR_Y: u16 = 0;

    pub static mut TEXT_COLOR: u8 = 0x0F;

    pub static mut FRAMEBUFFER_ADDR: u64 = 0;

    pub static mut FRAMEBUFFER_PITCH: u32 = 0;

    pub static mut FRAMEBUFFER_WIDTH: u32 = 0;

    pub static mut FRAMEBUFFER_HEIGHT: u32 = 0;

    pub static mut FRAMEBUFFER_BPP: u8 = 0;

    pub static mut FRAMEBUFFER_MAPPED: bool = false;

    pub static mut ACTIVE_FG_COLOR: u32 = 0xFFFFFF;

    pub static mut ACTIVE_BG_COLOR: u32 = 0x000000;

    pub static mut VGA_BUSY: bool = false;

    static mut TIMER_TICKS: u64 = 0;

    pub(super) static mut SHADOW_CH: [u8; MAX_SHADOW_CELLS] = [b' '; MAX_SHADOW_CELLS];
    pub(super) static mut SHADOW_ATTR: [u8; MAX_SHADOW_CELLS] = [0x0F; MAX_SHADOW_CELLS];
    pub(super) static mut PRESENTED_CH: [u8; MAX_SHADOW_CELLS] = [b' '; MAX_SHADOW_CELLS];
    pub(super) static mut PRESENTED_ATTR: [u8; MAX_SHADOW_CELLS] = [0x0F; MAX_SHADOW_CELLS];
    pub(super) static mut SHADOW_COLS: usize = 0;
    pub(super) static mut SHADOW_ROWS: usize = 0;
    static mut SHADOW_INITIALIZED: bool = false;
    pub(super) static mut DIRTY_MIN_ROW: usize = usize::MAX;
    pub(super) static mut DIRTY_MAX_ROW: usize = 0;
    pub(super) static mut BATCH_DEPTH: u32 = 0;
    static mut LAST_DRAW_CURSOR_X: u32 = 0;
    static mut LAST_DRAW_CURSOR_Y: u32 = 0;
    static mut LAST_DRAW_CURSOR_VISIBLE: bool = false;

    /// Validates linear framebuffer address, pitch, resolution and 32-bpp format.
    #[inline(always)]
    pub const fn is_valid_framebuffer_geometry(
        addr: u64,
        pitch: u32,
        width: u32,
        height: u32,
        bpp: u8,
    ) -> bool {
        if addr == 0 || bpp != 32 || width < 8 || height < 16 {
            return false;
        }
        let Some(min_pitch) = width.checked_mul(4) else {
            return false;
        };
        if pitch < min_pitch {
            return false;
        }
        let Some(fb_size) = (height as u64).checked_mul(pitch as u64) else {
            return false;
        };
        if cfg!(target_arch = "x86") {
            match addr.checked_add(fb_size) {
                Some(end) => end <= (u32::MAX as u64),
                None => false,
            }
        } else {
            addr.checked_add(fb_size).is_some()
        }
    }

    #[inline(always)]
    pub fn fb_active() -> bool {
        // SAFETY: Reads framebuffer readiness and geometry fields without creating aliasing refs.
        unsafe {
            FRAMEBUFFER_MAPPED
                && is_valid_framebuffer_geometry(
                    FRAMEBUFFER_ADDR,
                    FRAMEBUFFER_PITCH,
                    FRAMEBUFFER_WIDTH,
                    FRAMEBUFFER_HEIGHT,
                    FRAMEBUFFER_BPP,
                )
        }
    }

    #[inline(always)]
    fn active_grid_dims() -> (usize, usize) {
        if fb_active() {
            // SAFETY: Reads static framebuffer dimensions under `CONSOLE_LOCK` serialization.
            unsafe {
                let cols = (FRAMEBUFFER_WIDTH / 8).clamp(1, MAX_SHADOW_COLS as u32) as usize;
                let rows = (FRAMEBUFFER_HEIGHT / 16).clamp(1, MAX_SHADOW_ROWS as u32) as usize;
                (cols, rows)
            }
        } else {
            (80, 25)
        }
    }

    #[inline(always)]
    fn attr_colors(attr: u8) -> (u32, u32) {
        let fg = PALETTE_RGB[(attr & 0x0F) as usize];
        let bg = PALETTE_RGB[((attr >> 4) & 0x0F) as usize];
        (fg, bg)
    }

    /// Marks `row` as needing framebuffer/VGA redraw during the next console flush.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    #[inline(always)]
    unsafe fn mark_dirty_row(row: usize) {
        if row < DIRTY_MIN_ROW {
            DIRTY_MIN_ROW = row;
        }
        if row > DIRTY_MAX_ROW {
            DIRTY_MAX_ROW = row;
        }
    }

    /// Initializes the in-RAM shadow and presented cell grids to match active dimensions.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    pub(super) unsafe fn ensure_shadow_ready() {
        let (cols, rows) = active_grid_dims();
        if !SHADOW_INITIALIZED || SHADOW_COLS != cols || SHADOW_ROWS != rows {
            SHADOW_COLS = cols;
            SHADOW_ROWS = rows;
            let total = cols * rows;
            SHADOW_CH[..total].fill(b' ');
            SHADOW_ATTR[..total].fill(TEXT_COLOR);
            PRESENTED_CH[..total].fill(b' ');
            PRESENTED_ATTR[..total].fill(TEXT_COLOR);
            DIRTY_MIN_ROW = usize::MAX;
            DIRTY_MAX_ROW = 0;
            SHADOW_INITIALIZED = true;
            LAST_DRAW_CURSOR_VISIBLE = false;
        }
    }

    /// Clears the shadow and presented grids cleanly after a full screen wipe.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK` and have cleared hardware display to `TEXT_COLOR`.
    pub(super) unsafe fn shadow_reset_clean() {
        let (cols, rows) = active_grid_dims();
        SHADOW_COLS = cols;
        SHADOW_ROWS = rows;
        let total = cols * rows;
        SHADOW_CH[..total].fill(b' ');
        SHADOW_ATTR[..total].fill(TEXT_COLOR);
        PRESENTED_CH[..total].fill(b' ');
        PRESENTED_ATTR[..total].fill(TEXT_COLOR);
        DIRTY_MIN_ROW = usize::MAX;
        DIRTY_MAX_ROW = 0;
        SHADOW_INITIALIZED = true;
        LAST_DRAW_CURSOR_VISIBLE = false;
    }

    /// Updates a single cell inside the in-RAM shadow grid and marks its row dirty.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    #[inline(always)]
    pub(super) unsafe fn shadow_set_cell(col: usize, row: usize, ch: u8, attr: u8) {
        ensure_shadow_ready();
        if col < SHADOW_COLS && row < SHADOW_ROWS {
            let idx = row * SHADOW_COLS + col;
            SHADOW_CH[idx] = ch;
            SHADOW_ATTR[idx] = attr;
            mark_dirty_row(row);
        }
    }

    /// Scrolls the in-RAM shadow text grid up by one row without reading hardware VRAM/MMIO.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    pub(super) unsafe fn shadow_scroll_up_one() {
        ensure_shadow_ready();
        let cols = SHADOW_COLS;
        let rows = SHADOW_ROWS;
        if cols == 0 || rows <= 1 {
            return;
        }
        let total = cols * rows;
        SHADOW_CH[..total].copy_within(cols..total, 0);
        SHADOW_ATTR[..total].copy_within(cols..total, 0);
        let last_row_start = total - cols;
        SHADOW_CH[last_row_start..total].fill(b' ');
        SHADOW_ATTR[last_row_start..total].fill(TEXT_COLOR);
        DIRTY_MIN_ROW = 0;
        DIRTY_MAX_ROW = rows - 1;
    }

    /// Flushes dirty shadow cells to the active display (linear framebuffer or 0xB8000 text MMIO).
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK` and satisfy framebuffer mapping invariants when
    /// `fb_active()` is true.
    pub(super) unsafe fn flush_dirty_cells() {
        ensure_shadow_ready();
        let cols = SHADOW_COLS;
        let rows = SHADOW_ROWS;

        if fb_active() {
            hide_mouse_graphics();
            if LAST_DRAW_CURSOR_VISIBLE {
                restore_cursor_cell_from_presented(LAST_DRAW_CURSOR_X, LAST_DRAW_CURSOR_Y);
                LAST_DRAW_CURSOR_VISIBLE = false;
            }

            if DIRTY_MIN_ROW <= DIRTY_MAX_ROW && cols > 0 && rows > 0 {
                let start_row = DIRTY_MIN_ROW.min(rows - 1);
                let end_row = DIRTY_MAX_ROW.min(rows - 1);
                for row in start_row..=end_row {
                    let row_base = row * cols;
                    for col in 0..cols {
                        let idx = row_base + col;
                        let ch = SHADOW_CH[idx];
                        let attr = SHADOW_ATTR[idx];
                        if ch != PRESENTED_CH[idx] || attr != PRESENTED_ATTR[idx] {
                            PRESENTED_CH[idx] = ch;
                            PRESENTED_ATTR[idx] = attr;
                            let (fg, bg) = attr_colors(attr);
                            draw_char(ch, col as u32, row as u32, fg, bg);
                        }
                    }
                }
                DIRTY_MIN_ROW = usize::MAX;
                DIRTY_MAX_ROW = 0;
            }

            if CURSOR_BLINK_STATE {
                draw_cursor(true);
                LAST_DRAW_CURSOR_X = CURSOR_X;
                LAST_DRAW_CURSOR_Y = CURSOR_Y;
                LAST_DRAW_CURSOR_VISIBLE = true;
            }
            show_mouse_graphics();
        } else {
            if DIRTY_MIN_ROW <= DIRTY_MAX_ROW && cols > 0 && rows > 0 {
                let start_row = DIRTY_MIN_ROW.min(rows - 1);
                let end_row = DIRTY_MAX_ROW.min(rows - 1);
                #[cfg(target_os = "none")]
                let buf = 0xB8000 as *mut u16;
                for row in start_row..=end_row {
                    let row_base = row * cols;
                    for col in 0..cols {
                        let idx = row_base + col;
                        let ch = SHADOW_CH[idx];
                        let attr = SHADOW_ATTR[idx];
                        if ch != PRESENTED_CH[idx] || attr != PRESENTED_ATTR[idx] {
                            PRESENTED_CH[idx] = ch;
                            PRESENTED_ATTR[idx] = attr;
                            #[cfg(target_os = "none")]
                            {
                                let val = ((attr as u16) << 8) | (ch as u16);
                                core::ptr::write_volatile(buf.add(idx), val);
                            }
                        }
                    }
                }
                DIRTY_MIN_ROW = usize::MAX;
                DIRTY_MAX_ROW = 0;
            }
            vga_set_hardware_cursor(TEXT_CURSOR_X, TEXT_CURSOR_Y);
        }
    }

    #[inline(always)]
    const fn build_pair_lut(fg: u32, bg: u32) -> [u64; 4] {
        let fg64 = fg as u64;
        let bg64 = bg as u64;
        [
            (bg64 << 32) | bg64,
            (fg64 << 32) | bg64,
            (bg64 << 32) | fg64,
            (fg64 << 32) | fg64,
        ]
    }

    /// Writes an 8-pixel glyph scanline directly into linear framebuffer RAM.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK` and pass a 4-byte-aligned `row_ptr` with room for 8 `u32` pixels.
    #[inline(always)]
    unsafe fn write_glyph_scanline(
        row_ptr: *mut u32,
        row_byte: u8,
        fg: u32,
        bg: u32,
        pair_lut: &[u64; 4],
    ) {
        if (row_ptr as usize).is_multiple_of(8) {
            let qptr = row_ptr as *mut u64;
            qptr.add(0).write(pair_lut[((row_byte >> 6) & 3) as usize]);
            qptr.add(1).write(pair_lut[((row_byte >> 4) & 3) as usize]);
            qptr.add(2).write(pair_lut[((row_byte >> 2) & 3) as usize]);
            qptr.add(3).write(pair_lut[(row_byte & 3) as usize]);
        } else {
            for x in 0..8usize {
                let bit = (row_byte & (1 << (7 - x))) != 0;
                row_ptr.add(x).write(if bit { fg } else { bg });
            }
        }
    }

    /// Restores a previously presented cell behind the software cursor.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK` and ensure framebuffer/shadow buffers remain mapped.
    #[inline(always)]
    unsafe fn restore_cursor_cell_from_presented(col: u32, row: u32) {
        if !fb_active() || (col as usize) >= SHADOW_COLS || (row as usize) >= SHADOW_ROWS {
            return;
        }
        let idx = (row as usize) * SHADOW_COLS + (col as usize);
        let ch = PRESENTED_CH[idx];
        let attr = PRESENTED_ATTR[idx];
        let (fg, bg) = attr_colors(attr);
        let pair_lut = build_pair_lut(fg, bg);
        let glyph_idx = ch as usize;
        let offset = glyph_idx * 16;
        if offset + 16 > FONT_DATA.len() {
            return;
        }
        let start_x = col * 8;
        let start_y = row * 16;
        if start_x + 8 > FRAMEBUFFER_WIDTH || start_y + 16 > FRAMEBUFFER_HEIGHT {
            return;
        }
        let fb = FRAMEBUFFER_ADDR as *mut u32;
        let pitch_pixels = FRAMEBUFFER_PITCH / 4;
        for y in 14..16u32 {
            let row_byte = FONT_DATA[offset + y as usize];
            let row_ptr = fb.add(((start_y + y) * pitch_pixels + start_x) as usize);
            write_glyph_scanline(row_ptr, row_byte, fg, bg, &pair_lut);
        }
    }

    /// Initializes the 80x25 VGA text buffer without holding `CONSOLE_LOCK`.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    pub(super) unsafe fn vga_init_locked() {
        #[cfg(target_os = "none")]
        {
            let buf = 0xB8000 as *mut u16;
            let blank = ((TEXT_COLOR as u16) << 8) | (b' ' as u16);
            let slice = core::slice::from_raw_parts_mut(buf, 80 * 25);
            slice.fill(blank);
        }
        TEXT_CURSOR_X = 0;
        TEXT_CURSOR_Y = 0;
        shadow_reset_clean();
        vga_set_hardware_cursor(0, 0);
    }

    #[no_mangle]
    pub extern "C" fn vga_init() {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Ring 0 VGA init executes under `CONSOLE_LOCK`.
        unsafe {
            vga_init_locked();
        }
    }

    #[no_mangle]
    pub extern "C" fn vga_set_color(fg: u8, bg: u8) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Updates scalar `TEXT_COLOR` under `CONSOLE_LOCK`.
        unsafe {
            TEXT_COLOR = ((bg & 0x0F) << 4) | (fg & 0x0F);
            ACTIVE_FG_COLOR = PALETTE_RGB[(fg & 0x0F) as usize];
            ACTIVE_BG_COLOR = PALETTE_RGB[(bg & 0x0F) as usize];
        }
    }

    /// Updates the text-mode cursor position inside the shadow grid without locking.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    pub(super) unsafe fn vga_set_cursor_pos_locked(row: u16, col: u16) {
        TEXT_CURSOR_X = col.min(79);
        TEXT_CURSOR_Y = row.min(24);
        vga_set_hardware_cursor(TEXT_CURSOR_X, TEXT_CURSOR_Y);
    }

    #[no_mangle]
    pub extern "C" fn vga_set_cursor_pos(row: u16, col: u16) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Bounds cursor to 80x25 text grid under `CONSOLE_LOCK`.
        unsafe {
            vga_set_cursor_pos_locked(row, col);
        }
    }

    #[no_mangle]
    pub extern "C" fn vga_get_cursor_col() -> u16 {
        // SAFETY: Scalar `u16` read of `TEXT_CURSOR_X` without creating aliasing references.
        unsafe { TEXT_CURSOR_X }
    }

    #[no_mangle]
    pub extern "C" fn vga_get_cursor_row() -> u16 {
        // SAFETY: Scalar `u16` read of `TEXT_CURSOR_Y` without creating aliasing references.
        unsafe { TEXT_CURSOR_Y }
    }

    /// Applies one text-mode byte to the shadow text grid without flushing MMIO.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    pub(super) unsafe fn raw_text_putchar(byte: u8) {
        ensure_shadow_ready();
        if byte == b'\n' {
            TEXT_CURSOR_X = 0;
            TEXT_CURSOR_Y += 1;
        } else if byte == b'\r' {
            TEXT_CURSOR_X = 0;
        } else if byte == 0x08 {
            if let Some(prev_x) = TEXT_CURSOR_X.checked_sub(1) {
                TEXT_CURSOR_X = prev_x;
                shadow_set_cell(
                    TEXT_CURSOR_X as usize,
                    TEXT_CURSOR_Y as usize,
                    b' ',
                    TEXT_COLOR,
                );
            }
        } else {
            shadow_set_cell(
                TEXT_CURSOR_X as usize,
                TEXT_CURSOR_Y as usize,
                byte,
                TEXT_COLOR,
            );
            TEXT_CURSOR_X += 1;
            if TEXT_CURSOR_X >= 80 {
                TEXT_CURSOR_X = 0;
                TEXT_CURSOR_Y += 1;
            }
        }

        while TEXT_CURSOR_Y >= 25 {
            shadow_scroll_up_one();
            TEXT_CURSOR_Y -= 1;
        }
    }

    #[no_mangle]
    pub extern "C" fn vga_putchar(c: core::ffi::c_char) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Ring 0 writes execute under `CONSOLE_LOCK` and stay within 80x25 bounds.
        unsafe {
            raw_text_putchar(c as u8);
            if BATCH_DEPTH == 0 {
                flush_dirty_cells();
            }
        }
    }

    /// Prints `len` characters from a C character buffer to the VGA text console.
    ///
    /// # Safety
    ///
    /// Callers must ensure `str` points to at least `len` readable bytes valid for the duration
    /// of the call.
    #[no_mangle]
    pub unsafe extern "C" fn vga_print_n(str: *const core::ffi::c_char, len: u64) {
        let _guard = CONSOLE_LOCK.lock();
        for i in 0..len {
            // SAFETY: Caller guarantees `str` is valid for `len` bytes.
            raw_text_putchar(*str.offset(i as isize) as u8);
        }
        if BATCH_DEPTH == 0 {
            flush_dirty_cells();
        }
    }

    #[no_mangle]
    pub extern "C" fn vga_backspace() {
        vga_putchar(0x08 as core::ffi::c_char);
    }

    /// Clears from `col` to end of current text row inside shadow grid without flushing.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    pub(super) unsafe fn vga_clear_line_from_locked(col: u16) {
        let start = col.min(79);
        for x in start..80 {
            shadow_set_cell(x as usize, TEXT_CURSOR_Y as usize, b' ', TEXT_COLOR);
        }
        TEXT_CURSOR_X = start;
    }

    #[no_mangle]
    pub extern "C" fn vga_clear_line_from(col: u16) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Clamps `col` to 0..80 and updates shadow + 0xB8000 text row under `CONSOLE_LOCK`.
        unsafe {
            vga_clear_line_from_locked(col);
            if BATCH_DEPTH == 0 {
                flush_dirty_cells();
            }
        }
    }

    static mut TEXT_MOUSE_VISIBLE: bool = false;
    static mut TEXT_MOUSE_X: u16 = 0;
    static mut TEXT_MOUSE_Y: u16 = 0;
    static mut TEXT_MOUSE_CH: u8 = b' ';
    static mut TEXT_MOUSE_ATTR: u8 = 0x0F;

    /// Overlays a highlight cell at the pointing device position in VGA text mode.
    ///
    /// The underlying character and attribute are saved so [`vga_clear_mouse_text`] can
    /// restore the original console content. Callers must execute in Ring 0 and already
    /// hold `CONSOLE_LOCK` (as `vga_draw_mouse` does).
    #[no_mangle]
    pub extern "C" fn vga_draw_mouse_text(x: u16, y: u16) {
        // SAFETY: Runs under `CONSOLE_LOCK` from `vga_draw_mouse` and only rewrites one
        // bounds-checked shadow cell plus the matching dirty row flush.
        unsafe {
            if TEXT_MOUSE_VISIBLE {
                vga_clear_mouse_text(TEXT_MOUSE_X, TEXT_MOUSE_Y);
            }
            let col = x.min(79) as usize;
            let row = y.min(24) as usize;
            ensure_shadow_ready();
            if col >= SHADOW_COLS || row >= SHADOW_ROWS {
                return;
            }
            let idx = row * SHADOW_COLS + col;
            TEXT_MOUSE_CH = SHADOW_CH[idx];
            TEXT_MOUSE_ATTR = SHADOW_ATTR[idx];
            TEXT_MOUSE_X = col as u16;
            TEXT_MOUSE_Y = row as u16;
            TEXT_MOUSE_VISIBLE = true;
            // Swap foreground and background so the pointer cell is visible on any text.
            let highlight = ((TEXT_MOUSE_ATTR & 0x0F) << 4) | ((TEXT_MOUSE_ATTR >> 4) & 0x0F);
            shadow_set_cell(col, row, b' ', highlight);
            if BATCH_DEPTH == 0 {
                flush_dirty_cells();
            }
        }
    }

    /// Restores the console cell previously overlapped by the VGA text-mode pointer.
    ///
    /// Only the recorded pointer cell is restored; a stale coordinate is ignored so erased
    /// console content is never overwritten. Callers must execute in Ring 0 and already
    /// hold `CONSOLE_LOCK`.
    #[no_mangle]
    pub extern "C" fn vga_clear_mouse_text(x: u16, y: u16) {
        // SAFETY: Runs under `CONSOLE_LOCK` and restores one previously saved shadow cell.
        unsafe {
            if !TEXT_MOUSE_VISIBLE {
                return;
            }
            let col = (x as usize).min(79);
            let row = (y as usize).min(24);
            if col != TEXT_MOUSE_X as usize || row != TEXT_MOUSE_Y as usize {
                return;
            }
            ensure_shadow_ready();
            let highlight = ((TEXT_MOUSE_ATTR & 0x0F) << 4) | ((TEXT_MOUSE_ATTR >> 4) & 0x0F);
            let idx = row * SHADOW_COLS + col;
            // If console output overwrote the overlay cell, drop the pointer state instead
            // of restoring a stale character over newer text.
            if SHADOW_CH[idx] == b' ' && SHADOW_ATTR[idx] == highlight {
                shadow_set_cell(col, row, TEXT_MOUSE_CH, TEXT_MOUSE_ATTR);
                if BATCH_DEPTH == 0 {
                    flush_dirty_cells();
                }
            }
            TEXT_MOUSE_VISIBLE = false;
        }
    }

    #[cfg(not(test))]
    extern "C" {
        fn shell_handle_keypress(c: u8);
    }

    /// No-op test stub matching the external `shell_handle_keypress` FFI signature.
    ///
    /// # Safety
    /// Matches the `unsafe` FFI declaration for host tests; this stub performs no memory
    /// accesses or side effects.
    #[cfg(test)]
    unsafe fn shell_handle_keypress(_c: u8) {}

    pub fn handle_timer_tick() {
        for _ in 0..64 {
            let Some(mut b) = crate::serial::poll_byte() else {
                break;
            };
            if b == 0 {
                break;
            }
            if b == b'\r' {
                b = b'\n';
            }
            crate::tty::push_char(b);
            // SAFETY: Ring 0 timer tick dispatches serial input byte to external shell FFI handler.
            unsafe {
                shell_handle_keypress(b);
            }
        }

        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Runs only when `fb_active()` and `!VGA_BUSY` with valid framebuffer geometry.
        unsafe {
            if !fb_active() {
                return;
            }
            TIMER_TICKS = TIMER_TICKS.wrapping_add(1);
            if TIMER_TICKS.is_multiple_of(500) && !VGA_BUSY {
                ensure_shadow_ready();
                CURSOR_BLINK_STATE = !CURSOR_BLINK_STATE;
                hide_mouse_graphics();
                if CURSOR_BLINK_STATE {
                    draw_cursor(true);
                    LAST_DRAW_CURSOR_X = CURSOR_X;
                    LAST_DRAW_CURSOR_Y = CURSOR_Y;
                    LAST_DRAW_CURSOR_VISIBLE = true;
                } else if LAST_DRAW_CURSOR_VISIBLE {
                    restore_cursor_cell_from_presented(LAST_DRAW_CURSOR_X, LAST_DRAW_CURSOR_Y);
                    LAST_DRAW_CURSOR_VISIBLE = false;
                } else {
                    draw_cursor(false);
                }
                show_mouse_graphics();
            }
        }
    }

    /// Saves underlying framebuffer pixels and draws the 12x16 graphics mouse cursor.
    ///
    /// # Safety
    /// When `fb_active()` is true, `FRAMEBUFFER_ADDR` must point to a valid writable
    /// 4-byte-aligned 32-bpp linear framebuffer covering `FRAMEBUFFER_HEIGHT` rows of
    /// `FRAMEBUFFER_PITCH` bytes. Callers must ensure `px + 11` and `py + 15` do not overflow
    /// `u32` and synchronize access to `FRAMEBUFFER_*` and `SAVED_MOUSE_PIXELS`.
    pub unsafe fn draw_mouse_graphics(px: u32, py: u32) {
        if !fb_active() {
            return;
        }
        let fb = FRAMEBUFFER_ADDR as *mut u32;
        let pitch_pixels = FRAMEBUFFER_PITCH / 4;

        for y in 0..16 {
            let target_y = py + y;
            if target_y >= FRAMEBUFFER_HEIGHT {
                continue;
            }
            for x in 0..12 {
                let target_x = px + x;
                if target_x >= FRAMEBUFFER_WIDTH {
                    continue;
                }
                let pixel_idx = (target_y * pitch_pixels + target_x) as isize;
                SAVED_MOUSE_PIXELS[(y * 12 + x) as usize] = *fb.offset(pixel_idx);

                let bit_pos = 15 - x;
                let is_body = (MOUSE_CURSOR_BODY[y as usize] & (1 << bit_pos)) != 0;
                let is_outline = (MOUSE_CURSOR_OUTLINE[y as usize] & (1 << bit_pos)) != 0;

                if is_body {
                    *fb.offset(pixel_idx) = 0xFFFFFF;
                } else if is_outline {
                    *fb.offset(pixel_idx) = 0x000000;
                }
            }
        }
    }

    /// Restores framebuffer pixels previously saved underneath the graphics mouse cursor.
    ///
    /// # Safety
    /// When `fb_active()` is true, `FRAMEBUFFER_ADDR` must point to a valid writable
    /// 4-byte-aligned 32-bpp linear framebuffer covering `FRAMEBUFFER_HEIGHT` rows of
    /// `FRAMEBUFFER_PITCH` bytes. Callers must ensure `px + 11` and `py + 15` do not overflow
    /// `u32` and synchronize access to `FRAMEBUFFER_*` and `SAVED_MOUSE_PIXELS`.
    pub unsafe fn restore_mouse_graphics(px: u32, py: u32) {
        if !fb_active() {
            return;
        }
        let fb = FRAMEBUFFER_ADDR as *mut u32;
        let pitch_pixels = FRAMEBUFFER_PITCH / 4;

        for y in 0..16 {
            let target_y = py + y;
            if target_y >= FRAMEBUFFER_HEIGHT {
                continue;
            }
            for x in 0..12 {
                let target_x = px + x;
                if target_x >= FRAMEBUFFER_WIDTH {
                    continue;
                }
                let pixel_idx = (target_y * pitch_pixels + target_x) as isize;
                *fb.offset(pixel_idx) = SAVED_MOUSE_PIXELS[(y * 12 + x) as usize];
            }
        }
    }

    /// Hides the graphics mouse cursor by restoring its saved background pixels.
    ///
    /// # Safety
    /// Callers must synchronize access to `MOUSE_VISIBLE`, `MOUSE_X` and `MOUSE_Y` and satisfy
    /// the safety preconditions of [`restore_mouse_graphics`] when `MOUSE_VISIBLE` is true.
    pub unsafe fn hide_mouse_graphics() {
        if MOUSE_VISIBLE {
            restore_mouse_graphics(MOUSE_X, MOUSE_Y);
        }
    }

    /// Draws the graphics mouse cursor at its current coordinates when visible.
    ///
    /// # Safety
    /// Callers must synchronize access to `MOUSE_VISIBLE`, `MOUSE_X` and `MOUSE_Y` and satisfy
    /// the safety preconditions of [`draw_mouse_graphics`] when `MOUSE_VISIBLE` is true.
    pub unsafe fn show_mouse_graphics() {
        if MOUSE_VISIBLE {
            draw_mouse_graphics(MOUSE_X, MOUSE_Y);
        }
    }

    /// Renders an 8x16 glyph at the given character cell coordinates in the framebuffer.
    ///
    /// # Safety
    /// When `fb_active()` is true, `FRAMEBUFFER_ADDR` must point to a valid writable
    /// 4-byte-aligned 32-bpp linear framebuffer covering `FRAMEBUFFER_HEIGHT` rows of
    /// `FRAMEBUFFER_PITCH` bytes. Callers must ensure `char_col * 8 + 8` and
    /// `char_row * 16 + 16` do not overflow `u32` and synchronize access to `FRAMEBUFFER_*`.
    pub unsafe fn draw_char(c: u8, char_col: u32, char_row: u32, fg: u32, bg: u32) {
        if !fb_active() {
            return;
        }
        let glyph_idx = c as usize;
        let offset = glyph_idx * 16;
        if offset + 16 > FONT_DATA.len() {
            return;
        }
        let glyph = &FONT_DATA[offset..offset + 16];

        let fb = FRAMEBUFFER_ADDR as *mut u32;
        let pitch_pixels = FRAMEBUFFER_PITCH / 4;

        let start_x = char_col * 8;
        let start_y = char_row * 16;

        if start_x + 8 > FRAMEBUFFER_WIDTH || start_y + 16 > FRAMEBUFFER_HEIGHT {
            return;
        }

        let pair_lut = build_pair_lut(fg, bg);
        let mut row_ptr = fb.add((start_y * pitch_pixels + start_x) as usize);
        if c == b' ' {
            let bg64 = pair_lut[0];
            if (row_ptr as usize).is_multiple_of(8) && FRAMEBUFFER_PITCH.is_multiple_of(8) {
                for _ in 0..16 {
                    let qptr = row_ptr as *mut u64;
                    qptr.add(0).write(bg64);
                    qptr.add(1).write(bg64);
                    qptr.add(2).write(bg64);
                    qptr.add(3).write(bg64);
                    row_ptr = row_ptr.add(pitch_pixels as usize);
                }
            } else {
                for _ in 0..16 {
                    for x in 0..8usize {
                        row_ptr.add(x).write(bg);
                    }
                    row_ptr = row_ptr.add(pitch_pixels as usize);
                }
            }
            return;
        }

        for &row_byte in glyph {
            write_glyph_scanline(row_ptr, row_byte, fg, bg, &pair_lut);
            row_ptr = row_ptr.add(pitch_pixels as usize);
        }
    }

    /// Draws or erases the 8x2 underline text cursor at the current framebuffer cursor cell.
    ///
    /// # Safety
    /// When `fb_active()` is true, `FRAMEBUFFER_ADDR` must point to a valid writable
    /// 4-byte-aligned 32-bpp linear framebuffer covering `FRAMEBUFFER_HEIGHT` rows of
    /// `FRAMEBUFFER_PITCH` bytes. Callers must ensure `CURSOR_X * 8 + 8` and
    /// `CURSOR_Y * 16 + 16` do not overflow `u32` and synchronize access to `CURSOR_X`,
    /// `CURSOR_Y`, `ACTIVE_FG_COLOR`, `ACTIVE_BG_COLOR` and `FRAMEBUFFER_*`.
    pub unsafe fn draw_cursor(visible: bool) {
        if !fb_active() {
            return;
        }
        let fg = if visible {
            ACTIVE_FG_COLOR
        } else {
            ACTIVE_BG_COLOR
        };

        let start_x = CURSOR_X * 8;
        let start_y = CURSOR_Y * 16;

        if start_x + 8 > FRAMEBUFFER_WIDTH || start_y + 16 > FRAMEBUFFER_HEIGHT {
            return;
        }

        let fb = FRAMEBUFFER_ADDR as *mut u32;
        let pitch_pixels = FRAMEBUFFER_PITCH / 4;

        for y in 14..16 {
            let row_ptr = fb.add(((start_y + y) * pitch_pixels + start_x) as usize);
            for x in 0..8usize {
                row_ptr.add(x).write(fg);
            }
        }
    }

    /// Scrolls the active graphics framebuffer up by one 16-pixel text row.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK` and satisfy framebuffer mapping preconditions when
    /// `fb_active()` is true.
    pub unsafe fn scroll_up() {
        if !fb_active() {
            return;
        }
        shadow_scroll_up_one();
        if BATCH_DEPTH == 0 {
            flush_dirty_cells();
        }
    }

    pub fn draw_cell(row: u16, col: u16, ch: u8, fg: Color, bg: Color) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Bounds-checked 80x25 VGA cell write at 0xB8000 or mapped framebuffer draw.
        unsafe {
            let attr = ((bg as u8 & 0x0F) << 4) | (fg as u8 & 0x0F);
            ensure_shadow_ready();
            if (col as usize) < SHADOW_COLS && (row as usize) < SHADOW_ROWS {
                let idx = (row as usize) * SHADOW_COLS + (col as usize);
                SHADOW_CH[idx] = ch;
                SHADOW_ATTR[idx] = attr;
                PRESENTED_CH[idx] = ch;
                PRESENTED_ATTR[idx] = attr;
            }
            if fb_active() {
                draw_char(ch, col as u32, row as u32, fg.to_rgb(), bg.to_rgb());
            } else if row < 25 && col < 80 {
                #[cfg(target_os = "none")]
                {
                    let buf = 0xB8000 as *mut u16;
                    let val = ((attr as u16) << 8) | (ch as u16);
                    core::ptr::write_volatile(buf.add((row * 80 + col) as usize), val);
                }
                #[cfg(not(target_os = "none"))]
                {
                    let _ = (ch, fg, bg);
                }
            }
        }
    }

    #[no_mangle]
    pub extern "C" fn vga_draw_mouse(x: u16, y: u16) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Sets `VGA_BUSY` guard and draws graphics cursor under `CONSOLE_LOCK`.
        unsafe {
            VGA_BUSY = true;
            if fb_active() {
                hide_mouse_graphics();
                MOUSE_X = x as u32;
                MOUSE_Y = y as u32;
                MOUSE_VISIBLE = true;
                draw_mouse_graphics(MOUSE_X, MOUSE_Y);
            } else {
                vga_draw_mouse_text(x, y);
            }
            VGA_BUSY = false;
        }
    }

    #[no_mangle]
    pub extern "C" fn vga_clear_mouse(x: u16, y: u16) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Sets `VGA_BUSY` guard and restores pixels under `CONSOLE_LOCK`.
        unsafe {
            VGA_BUSY = true;
            if fb_active() {
                hide_mouse_graphics();
                if MOUSE_VISIBLE && MOUSE_X == x as u32 && MOUSE_Y == y as u32 {
                    MOUSE_VISIBLE = false;
                }
            } else {
                vga_clear_mouse_text(x, y);
            }
            VGA_BUSY = false;
        }
    }
}

pub mod pipe {
    pub static mut REDIRECT_TO_FILE: bool = false;

    pub static mut REDIRECT_BUFFER: [u8; 4096] = [0; 4096];

    pub static mut REDIRECT_LEN: usize = 0;

    pub static mut PIPE_BUFFER: [u8; 4096] = [0; 4096];

    pub static mut PIPE_LEN: usize = 0;

    pub static mut PIPE_ACTIVE: bool = false;

    pub static mut PIPE_READ_INDEX: usize = 0;
}

pub mod print {
    use super::buffer::{
        ensure_shadow_ready, fb_active, flush_dirty_cells, raw_text_putchar, shadow_reset_clean,
        shadow_scroll_up_one, shadow_set_cell, vga_clear_line_from_locked, vga_init_locked,
        vga_set_cursor_pos_locked, ACTIVE_BG_COLOR, ACTIVE_FG_COLOR, BATCH_DEPTH, CONSOLE_LOCK,
        FRAMEBUFFER_ADDR, FRAMEBUFFER_HEIGHT, FRAMEBUFFER_PITCH, FRAMEBUFFER_WIDTH,
        MAX_SHADOW_COLS, MAX_SHADOW_ROWS, TEXT_COLOR, VGA_BUSY,
    };
    use super::pipe::{REDIRECT_BUFFER, REDIRECT_LEN, REDIRECT_TO_FILE};
    use crate::vga::color::{Color, PALETTE_RGB};
    use crate::vga::cursor::{CURSOR_BLINK_STATE, CURSOR_X, CURSOR_Y};

    /// Controls whether kernel log records are rendered to VGA and mirrored to COM1.
    ///
    /// Enabled during early boot, then cleared when the interactive console takes over so
    /// run-time informational records stay in the system log ring buffer only.
    static mut KERNEL_LOG_CONSOLE: bool = true;

    /// RAII batch guard deferring console VRAM/MMIO flushes until dropped.
    pub struct BatchGuard;

    impl Drop for BatchGuard {
        fn drop(&mut self) {
            end_batch();
        }
    }

    /// Defers display blitting until a matching [`end_batch`] call completes.
    pub fn begin_batch() {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Modifies scalar `BATCH_DEPTH` under `CONSOLE_LOCK`.
        unsafe {
            BATCH_DEPTH = BATCH_DEPTH.saturating_add(1);
        }
    }

    /// Decrements batch nesting depth and flushes dirty shadow cells when returning to zero.
    pub fn end_batch() {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Decrements `BATCH_DEPTH` and flushes under `CONSOLE_LOCK`.
        unsafe {
            BATCH_DEPTH = BATCH_DEPTH.saturating_sub(1);
            if BATCH_DEPTH == 0 {
                VGA_BUSY = true;
                flush_dirty_cells();
                VGA_BUSY = false;
            }
        }
    }

    /// Executes `f` while batching all console mutations into a single display flush.
    pub fn with_batch<F: FnOnce() -> R, R>(f: F) -> R {
        begin_batch();
        let _batch_guard = BatchGuard;
        f()
    }

    /// Forces immediate presentation of all buffered dirty shadow cells to the active display.
    pub fn flush() {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: `CONSOLE_LOCK` is held while presenting dirty shadow cells to VRAM/framebuffer.
        unsafe {
            VGA_BUSY = true;
            flush_dirty_cells();
            VGA_BUSY = false;
        }
    }

    /// Clears the display and resets cursor/shadow state without acquiring `CONSOLE_LOCK`.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    unsafe fn raw_init() {
        VGA_BUSY = true;
        CURSOR_BLINK_STATE = true;
        if fb_active() {
            super::buffer::hide_mouse_graphics();
            CURSOR_X = 0;
            CURSOR_Y = 0;

            let fb = FRAMEBUFFER_ADDR as *mut u32;
            let pitch_pixels = FRAMEBUFFER_PITCH / 4;
            let total_pixels = (FRAMEBUFFER_HEIGHT * pitch_pixels) as usize;
            core::slice::from_raw_parts_mut(fb, total_pixels).fill(ACTIVE_BG_COLOR);
            shadow_reset_clean();
            super::buffer::draw_cursor(true);
            super::buffer::show_mouse_graphics();
        } else {
            vga_init_locked();
        }
        VGA_BUSY = false;
    }

    pub fn init() {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Executes full screen clear under `CONSOLE_LOCK`.
        unsafe {
            raw_init();
        }
    }

    /// Updates cursor coordinates inside `CONSOLE_LOCK` without flushing if batched.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    unsafe fn raw_set_cursor_pos(row: u16, col: u16) {
        CURSOR_BLINK_STATE = true;
        if fb_active() {
            let max_rows = (FRAMEBUFFER_HEIGHT / 16).clamp(1, MAX_SHADOW_ROWS as u32);
            let max_cols = (FRAMEBUFFER_WIDTH / 8).clamp(1, MAX_SHADOW_COLS as u32);
            CURSOR_Y = (row as u32).min(max_rows - 1);
            CURSOR_X = (col as u32).min(max_cols - 1);
            if BATCH_DEPTH == 0 {
                VGA_BUSY = true;
                flush_dirty_cells();
                VGA_BUSY = false;
            }
        } else {
            vga_set_cursor_pos_locked(row, col);
        }
    }

    pub fn set_cursor_pos(row: u16, col: u16) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Updates cursor coordinates under `CONSOLE_LOCK`.
        unsafe {
            raw_set_cursor_pos(row, col);
        }
    }

    pub fn get_cursor_col() -> u16 {
        // SAFETY: Scalar read of `CURSOR_X` or text cursor column without aliasing references.
        unsafe {
            if fb_active() {
                CURSOR_X as u16
            } else {
                super::buffer::vga_get_cursor_col()
            }
        }
    }

    pub fn get_cursor_row() -> u16 {
        // SAFETY: Scalar read of `CURSOR_Y` or text cursor row without aliasing references.
        unsafe {
            if fb_active() {
                CURSOR_Y as u16
            } else {
                super::buffer::vga_get_cursor_row()
            }
        }
    }

    pub fn get_text_cols() -> u16 {
        // SAFETY: Scalar read of `FRAMEBUFFER_WIDTH` and `FRAMEBUFFER_MAPPED` state.
        unsafe {
            if fb_active() {
                (FRAMEBUFFER_WIDTH / 8) as u16
            } else {
                80
            }
        }
    }

    pub fn get_text_rows() -> u16 {
        // SAFETY: Scalar read of `FRAMEBUFFER_HEIGHT` and `FRAMEBUFFER_MAPPED` state.
        unsafe {
            if fb_active() {
                (FRAMEBUFFER_HEIGHT / 16) as u16
            } else {
                25
            }
        }
    }

    pub fn backspace() {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Sets `VGA_BUSY` guard and updates shadow grid under `CONSOLE_LOCK`.
        unsafe {
            VGA_BUSY = true;
            CURSOR_BLINK_STATE = true;
            if fb_active() {
                if CURSOR_X > 0 {
                    CURSOR_X -= 1;
                    shadow_set_cell(CURSOR_X as usize, CURSOR_Y as usize, b' ', TEXT_COLOR);
                }
                if BATCH_DEPTH == 0 {
                    flush_dirty_cells();
                }
            } else {
                raw_text_putchar(0x08);
                if BATCH_DEPTH == 0 {
                    flush_dirty_cells();
                }
            }
            VGA_BUSY = false;
        }
    }

    /// Clears from `col` to end of active row inside `CONSOLE_LOCK`.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    unsafe fn raw_clear_line_from(col: u16) {
        CURSOR_BLINK_STATE = true;
        if fb_active() {
            let max_cols = (FRAMEBUFFER_WIDTH / 8).min(MAX_SHADOW_COLS as u32);
            for x in (col as u32)..max_cols {
                shadow_set_cell(x as usize, CURSOR_Y as usize, b' ', TEXT_COLOR);
            }
            if BATCH_DEPTH == 0 {
                VGA_BUSY = true;
                flush_dirty_cells();
                VGA_BUSY = false;
            }
        } else {
            vga_clear_line_from_locked(col);
            if BATCH_DEPTH == 0 {
                VGA_BUSY = true;
                flush_dirty_cells();
                VGA_BUSY = false;
            }
        }
    }

    pub fn clear_line_from(col: u16) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Clears line cells under `CONSOLE_LOCK`.
        unsafe {
            raw_clear_line_from(col);
        }
    }

    static mut ANSI_STATE: u8 = 0;
    static mut ANSI_PARAM_0: u16 = 0;
    static mut ANSI_PARAM_1: u16 = 0;
    static mut ANSI_HAS_PARAM: bool = false;
    static mut ANSI_PARAM_IDX: u8 = 0;

    /// Parses one ANSI escape byte inside `CONSOLE_LOCK`.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    unsafe fn handle_ansi_byte_locked(c: u8) -> bool {
        match ANSI_STATE {
            0 => {
                if c == 0x1B {
                    ANSI_STATE = 1;
                    ANSI_PARAM_0 = 0;
                    ANSI_PARAM_1 = 0;
                    ANSI_HAS_PARAM = false;
                    ANSI_PARAM_IDX = 0;
                    true
                } else {
                    false
                }
            }
            1 => {
                if c == b'[' {
                    ANSI_STATE = 2;
                } else if c == b'c' {
                    ANSI_STATE = 0;
                    raw_init();
                } else {
                    ANSI_STATE = 0;
                }
                true
            }
            2 => {
                if c.is_ascii_digit() {
                    ANSI_HAS_PARAM = true;
                    if ANSI_PARAM_IDX == 0 {
                        ANSI_PARAM_0 = ANSI_PARAM_0
                            .saturating_mul(10)
                            .saturating_add((c - b'0') as u16);
                    } else {
                        ANSI_PARAM_1 = ANSI_PARAM_1
                            .saturating_mul(10)
                            .saturating_add((c - b'0') as u16);
                    }
                } else if c == b';' {
                    ANSI_PARAM_IDX = 1;
                } else if c == b'?' {
                    // DEC private mode prefix
                } else if (0x40..=0x7E).contains(&c) {
                    ANSI_STATE = 0;
                    match c {
                        b'J' => {
                            raw_init();
                        }
                        b'H' | b'f' => {
                            let row = if ANSI_HAS_PARAM && ANSI_PARAM_0 > 0 {
                                ANSI_PARAM_0 - 1
                            } else {
                                0
                            };
                            let col = if ANSI_PARAM_IDX > 0 && ANSI_PARAM_1 > 0 {
                                ANSI_PARAM_1 - 1
                            } else {
                                0
                            };
                            raw_set_cursor_pos(row, col);
                        }
                        b'K' => {
                            let col = if ANSI_PARAM_0 == 2 {
                                0
                            } else if fb_active() {
                                CURSOR_X as u16
                            } else {
                                super::buffer::TEXT_CURSOR_X
                            };
                            raw_clear_line_from(col);
                        }
                        b'm' => {
                            let code = if ANSI_HAS_PARAM { ANSI_PARAM_0 } else { 0 };
                            match code {
                                0 | 1 | 37 | 39 | 97 => raw_set_color(Color::White, Color::Black),
                                30 => raw_set_color(Color::Black, Color::Black),
                                31 | 91 => raw_set_color(Color::LightRed, Color::Black),
                                32 | 92 => raw_set_color(Color::LightGreen, Color::Black),
                                33 | 93 => raw_set_color(Color::Yellow, Color::Black),
                                34 | 94 => raw_set_color(Color::LightBlue, Color::Black),
                                35 | 95 => raw_set_color(Color::LightMagenta, Color::Black),
                                36 | 96 => raw_set_color(Color::LightCyan, Color::Black),
                                90 => raw_set_color(Color::DarkGrey, Color::Black),
                                _ => {}
                            }
                        }
                        _ => {}
                    }
                } else {
                    ANSI_STATE = 0;
                }
                true
            }
            _ => {
                ANSI_STATE = 0;
                false
            }
        }
    }

    /// Writes one byte to the in-RAM shadow text grid without flushing to VRAM/MMIO.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    #[inline(always)]
    unsafe fn raw_putchar(c: u8) {
        if handle_ansi_byte_locked(c) {
            return;
        }
        CURSOR_BLINK_STATE = true;
        if REDIRECT_TO_FILE {
            if REDIRECT_LEN < 4096 {
                REDIRECT_BUFFER[REDIRECT_LEN] = c;
                REDIRECT_LEN += 1;
            }
        } else if fb_active() {
            ensure_shadow_ready();
            let max_cols = (FRAMEBUFFER_WIDTH / 8).clamp(1, MAX_SHADOW_COLS as u32);
            let max_rows = (FRAMEBUFFER_HEIGHT / 16).clamp(1, MAX_SHADOW_ROWS as u32);

            if c == b'\n' {
                CURSOR_X = 0;
                CURSOR_Y += 1;
            } else if c == b'\r' {
                CURSOR_X = 0;
            } else if c == 0x08 {
                if CURSOR_X > 0 {
                    CURSOR_X -= 1;
                    shadow_set_cell(CURSOR_X as usize, CURSOR_Y as usize, b' ', TEXT_COLOR);
                }
            } else {
                shadow_set_cell(CURSOR_X as usize, CURSOR_Y as usize, c, TEXT_COLOR);
                CURSOR_X += 1;
                if CURSOR_X >= max_cols {
                    CURSOR_X = 0;
                    CURSOR_Y += 1;
                }
            }

            while CURSOR_Y >= max_rows {
                shadow_scroll_up_one();
                CURSOR_Y -= 1;
            }
        } else {
            raw_text_putchar(c);
        }
    }

    pub fn putchar(c: u8) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Updates shadow console grid and flushes dirty cells under `CONSOLE_LOCK`.
        unsafe {
            VGA_BUSY = true;
            raw_putchar(c);
            if BATCH_DEPTH == 0 && !REDIRECT_TO_FILE {
                flush_dirty_cells();
            }
            VGA_BUSY = false;
        }
    }

    pub fn print(s: &[u8]) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Batches the full slice `s` in RAM before one dirty-cell flush under `CONSOLE_LOCK`.
        unsafe {
            VGA_BUSY = true;
            for &c in s {
                raw_putchar(c);
            }
            if BATCH_DEPTH == 0 && !REDIRECT_TO_FILE {
                flush_dirty_cells();
            }
            VGA_BUSY = false;
        }
    }

    pub fn print_str(s: &str) {
        print(s.as_bytes());
    }

    pub fn print_u64(mut n: u64) {
        if n == 0 {
            putchar(b'0');
            return;
        }
        let mut buf = [0u8; 20];
        let mut i = buf.len();
        while n > 0 && i > 0 {
            i -= 1;
            buf[i] = b'0' + (n % 10) as u8;
            n /= 10;
        }
        print(&buf[i..]);
    }

    pub fn print_hex(mut n: u64) {
        if n == 0 {
            print_str("0x0");
            return;
        }
        print_str("0x");
        let mut buf = [0u8; 16];
        let mut i = buf.len();
        let hex_chars = b"0123456789ABCDEF";
        while n > 0 && i > 0 {
            i -= 1;
            buf[i] = hex_chars[(n & 0xF) as usize];
            n >>= 4;
        }
        print(&buf[i..]);
    }

    /// Sets active foreground and background attributes without locking `CONSOLE_LOCK`.
    ///
    /// # Safety
    /// Caller must hold `CONSOLE_LOCK`.
    #[inline(always)]
    unsafe fn raw_set_color(fg: Color, bg: Color) {
        let fg_idx = fg as u8 & 0x0F;
        let bg_idx = bg as u8 & 0x0F;
        TEXT_COLOR = (bg_idx << 4) | fg_idx;
        ACTIVE_FG_COLOR = PALETTE_RGB[fg_idx as usize];
        ACTIVE_BG_COLOR = PALETTE_RGB[bg_idx as usize];
    }

    pub fn set_color(fg: Color, bg: Color) {
        let _guard = CONSOLE_LOCK.lock();
        // SAFETY: Updates scalar console color statics under `CONSOLE_LOCK`.
        unsafe {
            raw_set_color(fg, bg);
        }
    }

    /// Returns whether a kernel record of `level` should be rendered to the console.
    #[inline(always)]
    pub(super) const fn console_log_visible(console_enabled: bool, level: u8) -> bool {
        console_enabled || level <= keira_core::KERN_WARNING
    }

    /// Stops rendering informational kernel log records to VGA and COM1.
    ///
    /// Warning and higher-severity records stay visible on the console. Every record,
    /// including suppressed informational ones, remains in the kernel system log ring buffer.
    pub fn disable_kernel_log_console() {
        // SAFETY: Writes the scalar console log policy during boot handoff before the
        // interactive shell processes input or other cores emit kernel log records.
        unsafe {
            KERNEL_LOG_CONSOLE = false;
        }
    }

    pub fn kernel_log_sink(level: u8, _tag: &str, formatted: &str) {
        // SAFETY: Reads the scalar console log policy; the only write happens once at boot
        // handoff before interactive input or concurrent log records are processed.
        if !console_log_visible(unsafe { KERNEL_LOG_CONSOLE }, level) {
            return;
        }

        // 1. Output to COM1 Serial (converting \n to \r\n for terminal formatting)
        for &b in formatted.as_bytes() {
            if b == b'\n' {
                crate::serial::uart::putchar(b'\r');
            }
            crate::serial::uart::putchar(b);
        }

        // 2. Render to active VGA display
        let fg = match level {
            keira_core::KERN_EMERG
            | keira_core::KERN_ALERT
            | keira_core::KERN_CRIT
            | keira_core::KERN_ERR => Color::LightRed,
            keira_core::KERN_WARNING => Color::Yellow,
            keira_core::KERN_NOTICE => Color::White,
            keira_core::KERN_INFO => Color::LightGrey,
            _ => Color::LightGrey,
        };
        set_color(fg, Color::Black);
        print_str(formatted);
        set_color(Color::LightGrey, Color::Black);
    }

    fn kernel_uptime_us() -> u64 {
        let nanos = keira_arch::timers::hpet_get_elapsed_nanos();
        if nanos > 0 {
            nanos / 1_000
        } else {
            keira_arch::timers::uptime_ms() * 1_000
        }
    }

    pub fn init_logging_sink() {
        keira_core::set_log_sink(kernel_log_sink);
        keira_core::set_uptime_provider(kernel_uptime_us);
    }

    pub fn print_boot_log(msg: &str, status: u8) {
        let level = match status {
            0 => keira_core::KERN_INFO,
            1 => keira_core::KERN_WARNING,
            _ => keira_core::KERN_ERR,
        };
        keira_core::klog_write(level, "boot", msg);
    }
}

pub use self::buffer::*;
pub use self::pipe::*;
pub use self::print::*;

#[cfg(test)]
mod tests {
    use crate::vga::color::Color;
    use crate::vga::font::get_glyph;

    #[test]
    fn test_color_to_rgb() {
        assert_eq!(Color::Black.to_rgb(), 0x000000);
        assert_eq!(Color::White.to_rgb(), 0xFFFFFF);
        assert_eq!(Color::Red.to_rgb(), 0xAA0000);
        assert_eq!(Color::LightGreen.to_rgb(), 0x55FF55);
        assert_eq!(Color::Yellow.to_rgb(), 0xFFFF55);
    }

    #[test]
    fn test_glyph_lookup() {
        let glyph_a = get_glyph(b'A');
        assert_eq!(glyph_a.len(), 16);

        let glyph_null = get_glyph(0);
        assert_eq!(glyph_null.len(), 16);

        // Verify non-empty glyph for printable character
        let has_set_bits = glyph_a.iter().any(|&row| row != 0);
        assert!(has_set_bits);
    }

    #[test]
    fn test_text_mode_cursor_bounds() {
        super::print::set_cursor_pos(10, 20);
        assert_eq!(super::print::get_cursor_row(), 10);
        assert_eq!(super::print::get_cursor_col(), 20);

        super::print::set_cursor_pos(0, 0);
        assert_eq!(super::print::get_cursor_row(), 0);
        assert_eq!(super::print::get_cursor_col(), 0);
    }

    #[test]
    fn test_ansi_clear_and_cursor_home() {
        super::print::set_cursor_pos(12, 34);
        assert_eq!(super::print::get_cursor_row(), 12);
        assert_eq!(super::print::get_cursor_col(), 34);

        // Emit ANSI clear screen and cursor home sequences
        super::print::print_str("\x1b[2J\x1b[H");

        assert_eq!(super::print::get_cursor_row(), 0);
        assert_eq!(super::print::get_cursor_col(), 0);

        // Test CUP with specific coordinates
        super::print::print_str("\x1b[5;10H");
        assert_eq!(super::print::get_cursor_row(), 4);
        assert_eq!(super::print::get_cursor_col(), 9);

        super::print::print_str("\x1b[2J\x1b[H");
        assert_eq!(super::print::get_cursor_row(), 0);
        assert_eq!(super::print::get_cursor_col(), 0);
    }

    #[test]
    fn test_ansi_sgr_color_handling() {
        // Emit ANSI color and reset sequences
        super::print::print_str("\x1b[31mRed\x1b[0mWhite");
        super::print::print_str("\x1b[32mGreen\x1b[39mDefault");
        super::print::print_str("\x1b[97mBrightWhite\x1b[mReset");
    }

    #[test]
    fn test_shadow_grid_scroll_and_batch_diff() {
        super::print::init();
        super::print::set_color(Color::LightGreen, Color::Black);
        super::print::with_batch(|| {
            for row in 0..30u64 {
                super::print::print_str("line-");
                super::print::print_u64(row);
                super::print::print_str("\n");
            }
        });

        // SAFETY: Host unit test reads static shadow arrays after batch flush completes.
        unsafe {
            let cols = *core::ptr::addr_of!(super::buffer::SHADOW_COLS);
            let depth = *core::ptr::addr_of!(super::buffer::BATCH_DEPTH);
            let dirty_min = *core::ptr::addr_of!(super::buffer::DIRTY_MIN_ROW);
            assert_eq!(cols, 80);
            assert_eq!(depth, 0);
            assert_eq!(dirty_min, usize::MAX);
            // Row 0 now contains "line-6" after scrolling 25-row screen across 30 lines
            let mut shadow_head = [0u8; 6];
            let mut presented_head = [0u8; 6];
            for (i, slot) in shadow_head.iter_mut().enumerate() {
                *slot = (*core::ptr::addr_of!(super::buffer::SHADOW_CH))[i];
                presented_head[i] = (*core::ptr::addr_of!(super::buffer::PRESENTED_CH))[i];
            }
            assert_eq!(&shadow_head, b"line-6");
            assert_eq!(&presented_head, b"line-6");
        }
        super::print::set_color(Color::White, Color::Black);
        super::print::init();
    }

    #[test]
    fn test_console_log_visibility_policy() {
        assert!(super::print::console_log_visible(
            true,
            keira_core::KERN_INFO
        ));
        assert!(!super::print::console_log_visible(
            false,
            keira_core::KERN_INFO
        ));
        assert!(super::print::console_log_visible(
            false,
            keira_core::KERN_WARNING
        ));
        assert!(super::print::console_log_visible(
            false,
            keira_core::KERN_ERR
        ));
    }

    #[test]
    fn test_framebuffer_geometry_validation() {
        assert!(super::buffer::is_valid_framebuffer_geometry(
            0xFD00_0000,
            4096,
            1024,
            768,
            32
        ));
        assert!(!super::buffer::is_valid_framebuffer_geometry(
            0, 4096, 1024, 768, 32
        ));
        assert!(!super::buffer::is_valid_framebuffer_geometry(
            0xB8000, 160, 80, 25, 16
        ));
        assert!(!super::buffer::is_valid_framebuffer_geometry(
            0xFD00_0000,
            2048,
            1024,
            768,
            32
        ));
        assert!(!super::buffer::is_valid_framebuffer_geometry(
            0xFD00_0000,
            4096,
            4,
            768,
            32
        ));
    }
}
