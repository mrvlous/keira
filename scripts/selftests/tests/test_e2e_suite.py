#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
#
# Unit Tests for Keira QEMU E2E Verification Suite
# Copyright (C) 2026 Moh. Ananda Firmansyah Putra

"""Host-side unit tests for scripts/selftests/e2e_suite.py and e2e modules."""

import unittest
import urllib.error
import urllib.request

import e2e_suite
from e2e.http_server import LocalApiServer
from e2e.monitor import load_vga_font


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


if __name__ == "__main__":
    unittest.main()
