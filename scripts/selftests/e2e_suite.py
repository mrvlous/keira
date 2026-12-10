#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
#
# Comprehensive QEMU End-to-End Verification Runner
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

"""CLI entrypoint for the Keira Kernel dual-architecture E2E verification suite."""

import argparse
import sys

from e2e import LocalApiServer, verify_bare_iso, verify_i686_full, verify_x86_64_full

def parse_args(argv=None):
    """Parses command-line arguments for the E2E verification runner."""
    parser = argparse.ArgumentParser(
        description="Run comprehensive QEMU E2E verification across x86_64 and i686."
    )
    parser.add_argument(
        "--arch",
        choices=("all", "x86_64", "i686"),
        default="all",
        help="Target architecture profile to verify (default: all).",
    )
    parser.add_argument(
        "--offline",
        action="store_true",
        help="Skip public internet HTTP/HTTPS checks and test local SLIRP HTTP only.",
    )
    parser.add_argument(
        "--screenshots-dir",
        default="build/e2e_screenshots",
        help="Directory where PNG screendumps are stored (default: build/e2e_screenshots).",
    )
    parser.add_argument(
        "--port",
        type=int,
        default=8091,
        help="Local HTTP API server port for QEMU SLIRP tests (default: 8091).",
    )
    return parser.parse_args(argv)

def main(argv=None):
    """Executes selected E2E verification suites and returns an exit status code."""
    args = parse_args(argv)
    api_server = LocalApiServer(port=args.port)
    api_server.start()

    results = {}
    online = not args.offline
    try:
        if args.arch in ("all", "x86_64"):
            results["x86_64_bare"] = verify_bare_iso("x86_64", args.screenshots_dir)
            results["x86_64_full"] = verify_x86_64_full(
                api_server, args.screenshots_dir, online=online
            )
        if args.arch in ("all", "i686"):
            results["i686_bare"] = verify_bare_iso("i686", args.screenshots_dir)
            results["i686_full"] = verify_i686_full(
                api_server, args.screenshots_dir, online=online
            )
    finally:
        api_server.stop()

    print(f"\n{'=' * 70}")
    print("COMPLETE E2E VERIFICATION SUMMARY:")
    for name, passed in results.items():
        print(f"  {name:15s}: {'PASSED' if passed else 'FAILED'}")
    print(f"{'=' * 70}")
    return 0 if all(results.values()) else 1

if __name__ == "__main__":
    sys.exit(main())
