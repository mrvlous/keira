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

"""Host-side unit tests for scripts/selftests/e2e_suite.py and e2e modules."""

import os
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.error
import urllib.request
from unittest.mock import Mock, patch

import e2e_suite
from e2e.http_server import LocalApiServer
from e2e.monitor import (
    QemuMonitor,
    SerialDrain,
    decode_ppm_text,
    load_vga_font,
    wait_for_serial,
)
from e2e.suites import _test_failed
from e2e.supervisor import verify_all_supervisor_cmds

class TestE2eCli(unittest.TestCase):
    """Tests CLI argument parsing for e2e_suite."""

    def test_defaults(self):
        args = e2e_suite.parse_args([])
        self.assertEqual(args.arch, "all")
        self.assertFalse(args.offline)
        self.assertEqual(args.screenshots_dir, "build/e2e_screenshots")
        self.assertEqual(args.port, 8091)

    def test_custom_flags(self):
        args = e2e_suite.parse_args(
            ["--arch", "x86_64", "--offline", "--port", "9099", "--screenshots-dir", "/tmp/shots"]
        )
        self.assertEqual(args.arch, "x86_64")
        self.assertTrue(args.offline)
        self.assertEqual(args.port, 9099)
        self.assertEqual(args.screenshots_dir, "/tmp/shots")

class TestLocalApiServer(unittest.TestCase):
    """Tests local HTTP server routing and request tracking."""

    def test_routes_and_hit_tracking(self):
        server = LocalApiServer(port=0)
        server.start()
        try:
            url = f"http://127.0.0.1:{server.port}/api/status"
            with urllib.request.urlopen(url, timeout=5) as resp:
                self.assertEqual(resp.status, 200)
                body = resp.read().decode("utf-8")
                self.assertIn('"system":"keira"', body)

            dl_url = f"http://127.0.0.1:{server.port}/download/sample.txt"
            with urllib.request.urlopen(dl_url, timeout=5) as resp:
                self.assertEqual(resp.status, 200)
                self.assertIn("KEIRA_NETWORK_DOWNLOAD_VERIFIED_SUCCESS_2026", resp.read().decode())

            with self.assertRaises(urllib.error.HTTPError) as ctx:
                urllib.request.urlopen(f"http://127.0.0.1:{server.port}/unknown", timeout=5)
            self.assertEqual(ctx.exception.code, 404)

            self.assertEqual(server.hits(), {"/api/status", "/download/sample.txt", "/unknown"})
            server.clear_hits()
            self.assertEqual(server.hits(), set())
        finally:
            server.stop()

class TestVgaFontLoader(unittest.TestCase):
    """Tests 8x16 VGA font glyph map loading."""

    def test_load_vga_font_maps_ascii(self):
        full_map, top14_map = load_vga_font("crates/io/src/vga/vga_font.bin")
        self.assertIn("A", full_map.values())
        self.assertIn("0", full_map.values())
        self.assertGreater(len(top14_map), 50)

class TestPpmDecode(unittest.TestCase):
    """Tests VGA screendump decoding against truncated PPM dumps."""

    def _write(self, data):
        fd, path = tempfile.mkstemp(suffix=".ppm")
        os.write(fd, data)
        os.close(fd)
        self.addCleanup(os.remove, path)
        return path

    def test_truncated_pixels_rejected(self):
        path = self._write(b"P6\n8 16\n255\n" + b"\x00" * 10)
        with self.assertRaises(ValueError):
            decode_ppm_text(path, ({}, {}))

    def test_truncated_header_rejected(self):
        path = self._write(b"P6\n8 16")
        with self.assertRaises(ValueError):
            decode_ppm_text(path, ({}, {}))

    def test_blank_screen_decodes(self):
        path = self._write(b"P6\n8 16\n255\n" + b"\x00" * (8 * 16 * 3))
        self.assertEqual(decode_ppm_text(path, ({}, {})), "")

class TestSerialWait(unittest.TestCase):
    """Tests serial boot detection and timeout handling."""

    def test_timeout_on_partial_output(self):
        proc = subprocess.Popen(
            [sys.executable, "-u", "-c", "import time; print('booting', end=''); time.sleep(5)"],
            stdout=subprocess.PIPE,
        )
        try:
            start = time.monotonic()
            ok, output = wait_for_serial(proc, "ready", timeout=0.3)
            self.assertFalse(ok)
            self.assertEqual(output, "booting")
            self.assertLess(time.monotonic() - start, 2)
        finally:
            proc.kill()
            proc.communicate()

    def test_marker_without_newline(self):
        proc = subprocess.Popen(
            [sys.executable, "-u", "-c", "print('ready', end='')"], stdout=subprocess.PIPE
        )
        try:
            self.assertEqual(wait_for_serial(proc, "ready", timeout=2), (True, "ready"))
        finally:
            proc.communicate()

class TestSerialDrain(unittest.TestCase):
    """Tests background draining of QEMU serial output."""

    def test_drain_prevents_pipe_stall(self):
        script = (
            "import sys; "
            "sys.stdout.write('a' * 200000 + 'READY'); "
            "sys.stdout.flush()"
        )
        proc = subprocess.Popen(
            [sys.executable, "-u", "-c", script],
            stdout=subprocess.PIPE,
            text=True,
        )
        proc.serial_drain = SerialDrain(proc.stdout)
        try:
            ok, output = wait_for_serial(proc, "READY", timeout=5)
            self.assertTrue(ok)
            self.assertEqual(output.count("a"), 200000)
        finally:
            proc.kill()
            proc.wait(timeout=5)
            proc.stdout.close()

class TestSupervisorCommands(unittest.TestCase):
    """Tests that command failures cannot be hidden by later output."""

    def test_command_timeout_fails(self):
        mon = Mock()
        mon.send_cmd_wait.side_effect = [(True, "rnginfo, entropy insmod"), (False, "timeout")]
        self.assertFalse(verify_all_supervisor_cmds(None, mon, "x86_64"))

    def test_unknown_command_fails(self):
        mon = Mock()
        mon.send_cmd_wait.side_effect = [
            (True, "rnginfo, entropy insmod"), (True, "Unknown command")
        ]
        self.assertFalse(verify_all_supervisor_cmds(None, mon, "i686"))

class TestFailureMarkers(unittest.TestCase):
    """Tests userland failure marker detection."""

    def test_failure_markers(self):
        self.assertTrue(_test_failed("[FAIL] test"))
        self.assertTrue(_test_failed("[FAILED] test"))
        self.assertTrue(_test_failed("[FAILURE] test"))
        self.assertTrue(_test_failed("[CHILD ERROR] test"))
        self.assertTrue(_test_failed("[ASSERTION FAILED] test"))
        self.assertFalse(_test_failed("[OK] test"))

class TestCommandWait(unittest.TestCase):
    """Tests command completion detection."""

    @patch("e2e.monitor.time.sleep")
    def test_wait_for_vga_text(self, _sleep):
        mon = Mock()
        mon.get_vga_text.side_effect = ["booting", "keira:/#"]
        ok, text = QemuMonitor.wait_for_vga_text(mon, "keira:/#", timeout=5)
        self.assertTrue(ok)
        self.assertIn("keira:/#", text)

    @patch("e2e.monitor.time.sleep")
    def test_wait_for_vga_text_timeout(self, _sleep):
        mon = Mock()
        mon.get_vga_text.return_value = "booting"
        with patch("e2e.monitor.time.monotonic", side_effect=[0, 0, 2]):
            ok, text = QemuMonitor.wait_for_vga_text(mon, "keira:/#", timeout=1)
        self.assertFalse(ok)
        self.assertEqual(text, "booting")

    @patch("e2e.monitor.write_serial_paced")
    @patch("e2e.monitor.time.sleep")
    def test_stale_prompt_does_not_pass(self, _sleep, _write):
        mon = Mock()
        mon.get_vga_text.return_value = "ring0@keira:/#"
        with patch("e2e.monitor.time.time", side_effect=[0, 0, 2]):
            ok, _ = QemuMonitor.send_cmd_wait(
                mon, None, "system", timeout=1, prompt_prefix="ring0@keira:"
            )
        self.assertFalse(ok)

if __name__ == "__main__":
    unittest.main()
