# SPDX-License-Identifier: GPL-2.0-only
#
# Local HTTP Test API Server for QEMU E2E Verification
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

"""Thread-safe local HTTP server serving JSON and binary test payloads."""

import http.server
import os
import re
import socketserver
import threading

def _read_kernel_version():
    """Extracts the workspace kernel release version string from Cargo.toml."""
    try:
        with open("Cargo.toml", "r", encoding="utf-8") as f:
            m = re.search(r'^version\s*=\s*"([^"]+)"', f.read(), re.MULTILINE)
        if m:
            return m.group(1)
    except OSError:
        pass
    return "0.11.0"

KERNEL_VERSION = _read_kernel_version()

class _MockApiHandler(http.server.SimpleHTTPRequestHandler):
    """Serves deterministic JSON and binary responses for SLIRP network tests."""

    server_ref = None

    def do_GET(self):
        """Handles HTTP GET requests and records requested paths."""
        if self.server_ref is not None:
            self.server_ref.record_hit(self.path)

        routes = {
            "/api/status": (
                b'{"status":"ok","system":"keira","arch":"dual"}\n',
                "application/json",
            ),
            "/api/time": (
                b'{"epoch":1731640000,"iso":"2026-11-26T16:00:00Z"}\n',
                "application/json",
            ),
            "/api/version": (
                (
                    f'{{"kernel":"keira-monolithic","version":"{KERNEL_VERSION}","abi":41}}\n'
                ).encode("utf-8"),
                "application/json",
            ),
            "/download/sample.txt": (
                b"KEIRA_NETWORK_DOWNLOAD_VERIFIED_SUCCESS_2026\n",
                "text/plain",
            ),
            "/download/firmware.bin": (
                b"\x7fELF\x02\x01\x01\x00" + b"\x00" * 504,
                "application/octet-stream",
            ),
        }

        if self.path not in routes:
            self.send_response(404)
            self.end_headers()
            return

        payload, content_type = routes[self.path]
        self.send_response(200)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def log_message(self, format, *args):  # pylint: disable=redefined-builtin
        """Suppresses standard HTTP access logs during automated test runs."""

class _ReusableTcpServer(socketserver.TCPServer):
    """TCP server allowing immediate socket address reuse."""

    allow_reuse_address = True

class LocalApiServer:
    """Lifecycle wrapper around the local QEMU SLIRP HTTP verification server."""

    def __init__(self, port=8091):
        self.port = port
        self._lock = threading.Lock()
        self._served_paths = []
        self._httpd = None

    def record_hit(self, path):
        """Records a served URI path in a thread-safe manner."""
        with self._lock:
            self._served_paths.append(path)

    def clear_hits(self):
        """Clears the recorded request history."""
        with self._lock:
            self._served_paths.clear()

    def hits(self):
        """Returns a snapshot set of all served URI paths."""
        with self._lock:
            return set(self._served_paths)

    def start(self):
        """Starts the HTTP server on a background daemon thread."""
        handler_cls = type(
            "_BoundMockApiHandler",
            (_MockApiHandler,),
            {"server_ref": self},
        )
        self._httpd = _ReusableTcpServer(("", self.port), handler_cls)
        self.port = self._httpd.server_address[1]
        threading.Thread(target=self._httpd.serve_forever, daemon=True).start()
        print(f"[HTTP] Local test API server listening on port {self.port}")

    def stop(self):
        """Shuts down and closes the HTTP server."""
        if self._httpd is not None:
            self._httpd.shutdown()
            self._httpd.server_close()
            self._httpd = None
