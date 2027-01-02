# SPDX-License-Identifier: GPL-2.0-only
#
# Copyright (C) 2026 Moh. Ananda Firmansyah Putra
#
# This program is free software; you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation; version 2 of the License.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
# GNU General Public License for more details.

"""QEMU HMP monitor client, VGA font OCR decoder and paced serial helpers."""

import os
import selectors
import socket
import subprocess
import tempfile
import threading
import time

def load_vga_font(path="crates/io/src/vga/vga_font.bin"):
    """Loads 8x16 VGA font bitmaps for deterministic framebuffer OCR."""
    with open(path, "rb") as f:
        data = f.read()
    full_map, top14_map = {}, {}
    for ch in range(32, 127):
        glyph = data[ch * 16 : (ch + 1) * 16]
        k16 = int.from_bytes(glyph[:16], "big")
        k14 = int.from_bytes(glyph[:14], "big")
        full_map.setdefault(k16, chr(ch))
        top14_map.setdefault(k14, chr(ch))
    return full_map, top14_map

def decode_ppm_text(ppm_path, font_maps):
    """Decodes an 8x16 VGA text-mode PPM screendump into ASCII lines."""
    full_map, top14_map = font_maps
    with open(ppm_path, "rb") as f:
        data = f.read()

    tokens = []
    idx = 0
    while len(tokens) < 4 and idx < len(data):
        ch = data[idx : idx + 1]
        if ch.isspace():
            idx += 1
            continue
        if ch == b"#":
            while idx < len(data) and data[idx : idx + 1] not in (b"\n", b"\r"):
                idx += 1
            continue
        start = idx
        while idx < len(data) and not data[idx : idx + 1].isspace():
            idx += 1
        tokens.append(data[start:idx].decode("ascii", errors="replace"))
    if len(tokens) < 4:
        raise ValueError("incomplete PPM header")
    width, height = int(tokens[1]), int(tokens[2])
    expected = width * height * 3
    sep = 2 if data[idx : idx + 2] == b"\r\n" else 1
    rgb = data[idx + sep :]
    if len(rgb) < expected:
        raise ValueError("incomplete PPM pixel data")
    rgb = rgb[:expected]

    cols, rows = width // 8, height // 16
    out = []
    for row in range(rows):
        row_chars = []
        for col in range(cols):
            k16, k14 = 0, 0
            x0, y0 = col * 8, row * 16
            for y in range(16):
                row_byte = 0
                base = ((y0 + y) * width + x0) * 3
                for x in range(8):
                    idx = base + x * 3
                    if rgb[idx] > 30 or rgb[idx + 1] > 30 or rgb[idx + 2] > 30:
                        row_byte |= 1 << (7 - x)
                k16 = (k16 << 8) | row_byte
                if y < 14:
                    k14 = (k14 << 8) | row_byte
            ch = full_map.get(k16)
            if ch is None:
                ch = " " if k16 == 0 else top14_map.get(k14, "?")
            row_chars.append(ch)
        text_line = "".join(row_chars).rstrip()
        if text_line:
            out.append(text_line)
    return "\n".join(out)

def write_serial_paced(proc, text):
    """Writes text to QEMU COM1 stdin paced below the 16-byte 16550A FIFO depth."""
    for ch in text:
        proc.stdin.write(ch)
        proc.stdin.flush()
        time.sleep(0.004)

class SerialDrain:
    """Continuously drains a QEMU COM1 pipe so output never stalls the guest."""

    def __init__(self, stream):
        self._stream = stream
        self._cond = threading.Condition()
        self._buf = bytearray()
        self._eof = False
        self._thread = threading.Thread(target=self._drain, daemon=True)
        self._thread.start()

    def _drain(self):
        try:
            fd = self._stream.fileno()
            while True:
                chunk = os.read(fd, 4096)
                if not chunk:
                    break
                with self._cond:
                    self._buf.extend(chunk)
                    self._cond.notify_all()
        except (OSError, ValueError):
            pass
        finally:
            with self._cond:
                self._eof = True
                self._cond.notify_all()

    def wait_for(self, needle, timeout=30.0):
        """Waits for `needle` in buffered serial output, consuming it on return."""
        deadline = time.monotonic() + timeout
        with self._cond:
            while True:
                text = bytes(self._buf).decode(errors="replace")
                if needle in text:
                    self._buf.clear()
                    return True, text
                remaining = deadline - time.monotonic()
                if remaining <= 0 or self._eof:
                    self._buf.clear()
                    return False, text
                self._cond.wait(remaining)

def wait_for_serial(proc, needle, timeout=30.0):
    """Reads QEMU serial output until `needle` appears or `timeout` expires."""
    drain = getattr(proc, "serial_drain", None)
    if drain is not None:
        return drain.wait_for(needle, timeout)
    deadline = time.monotonic() + timeout
    buf = b""
    with selectors.DefaultSelector() as selector:
        selector.register(proc.stdout, selectors.EVENT_READ)
        while selector.select(max(0, deadline - time.monotonic())):
            chunk = os.read(proc.stdout.fileno(), 4096)
            if not chunk:
                break
            buf += chunk
            text = buf.decode(errors="replace")
            if needle in text:
                return True, text
            if time.monotonic() >= deadline:
                break
    return False, buf.decode(errors="replace")

class QemuMonitor:
    """Manages a QEMU HMP UNIX socket for VGA OCR polling and PNG captures."""

    def __init__(self, sock_path, screenshots_dir, font_path="crates/io/src/vga/vga_font.bin"):
        self.sock_path = sock_path
        self.screenshots_dir = screenshots_dir
        os.makedirs(self.screenshots_dir, exist_ok=True)
        self.font_maps = load_vga_font(font_path)
        self._sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self._sock.connect(sock_path)
        time.sleep(0.2)
        self._sock.recv(4096)

    def close(self):
        """Closes the HMP monitor socket."""
        self._sock.close()

    def capture_screenshot(self, name, arch):
        """Captures a QEMU VGA screendump and converts it to PNG."""
        raw_ppm = os.path.join(tempfile.gettempdir(), f"e2e_{arch}_{name}.ppm")
        if os.path.exists(raw_ppm):
            os.remove(raw_ppm)
        self._sock.sendall(f'screendump "{raw_ppm}"\n'.encode())
        time.sleep(0.35)
        try:
            self._sock.recv(4096)
        except OSError:
            pass
        if not os.path.exists(raw_ppm):
            print(f"  [WARN] Screendump failed for {arch}_{name}")
            return None
        out_png = os.path.join(self.screenshots_dir, f"e2e_{arch}_{name}.png")
        subprocess.run(
            ["ffmpeg", "-i", raw_ppm, "-frames:v", "1", out_png, "-y"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
        if os.path.exists(out_png):
            kb = os.path.getsize(out_png) // 1024
            print(f"  [SCREENSHOT] e2e_{arch}_{name}.png ({kb} KB)")
            return out_png
        return None

    def get_vga_text(self):
        """Polls the current VGA framebuffer and returns OCR text."""
        raw_ppm = os.path.join(tempfile.gettempdir(), "e2e_screen_poll.ppm")
        if os.path.exists(raw_ppm):
            os.remove(raw_ppm)
        self._sock.sendall(f'screendump "{raw_ppm}"\n'.encode())
        time.sleep(0.22)
        try:
            self._sock.recv(4096)
        except OSError:
            pass
        for _ in range(6):
            if not os.path.exists(raw_ppm):
                time.sleep(0.12)
                continue
            try:
                return decode_ppm_text(raw_ppm, self.font_maps)
            except (OSError, ValueError):
                time.sleep(0.12)
        return ""

    def wait_for_vga_text(self, needle, timeout=30.0, interval=0.75):
        """Polls the VGA OCR text until `needle` appears or `timeout` expires."""
        deadline = time.monotonic() + timeout
        last_txt = ""
        while time.monotonic() < deadline:
            last_txt = self.get_vga_text()
            if needle in last_txt:
                return True, last_txt
            time.sleep(interval)
        return False, last_txt

    def send_cmd_wait(self, proc, cmd, marker=None, timeout=8.0, delay=0.25, prompt_prefix=None):
        """Sends a shell command and waits for `marker` or a fresh `prompt_prefix`."""
        prev_txt = self.get_vga_text() if prompt_prefix else ""
        write_serial_paced(proc, cmd + "\n")
        time.sleep(delay)
        deadline = time.time() + timeout
        poll_interval = 1.5 if timeout >= 60.0 else 0.75
        last_txt = ""
        while time.time() < deadline:
            txt = self.get_vga_text()
            last_txt = txt
            lines = txt.splitlines()
            if marker and marker in txt:
                return True, txt
            if (
                not marker
                and prompt_prefix
                and txt != prev_txt
                and lines
                and lines[-1].strip().startswith(prompt_prefix)
                and cmd.split()[0] not in lines[-1]
            ):
                return True, txt
            time.sleep(poll_interval)
        if marker:
            return (marker in last_txt), last_txt
        if prompt_prefix:
            lines = last_txt.splitlines()
            ok = bool(
                last_txt != prev_txt
                and lines
                and lines[-1].strip().startswith(prompt_prefix)
                and cmd.split()[0] not in lines[-1]
            )
            return ok, last_txt
        return True, last_txt

    @staticmethod
    def send_lines(proc, lines, delay=0.35):
        """Sends multi-line commands sequentially with pacing delay."""
        for raw in lines.strip().splitlines():
            line = raw.strip()
            if not line:
                continue
            write_serial_paced(proc, line + "\n")
            time.sleep(delay)
