#!/usr/bin/env python3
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

"""Subsystem Maintainer Query Utility for Keira Kernel.

Queries subsystem maintainership from MAINTAINERS matching file paths and glob
patterns. Modeled after Linux kernel scripts/get_maintainer.pl.
"""

import fnmatch
import os
import sys

def parse_maintainers(file_path="MAINTAINERS"):
    if not os.path.exists(file_path):
        return None

    sections = []
    current_title = None
    current_entries = []

    with open(file_path, "r", encoding="utf-8") as f:
        for raw_line in f:
            stripped = raw_line.strip()
            if not stripped or stripped.startswith("#"):
                continue
            if raw_line[0] in " \t":
                continue
            if stripped.startswith(("P:", "M:", "W:", "S:", "F:")):
                if current_title is None:
                    continue
                key, val = stripped.split(":", 1)
                current_entries.append((key.strip(), val.strip()))
            else:
                if current_title and current_entries:
                    sections.append((current_title, current_entries))
                    current_entries = []
                current_title = stripped

    if current_title and current_entries:
        sections.append((current_title, current_entries))

    return sections

def find_maintainers(target_path, sections):
    specific = []
    fallback = []
    norm_target = target_path[2:] if target_path.startswith("./") else target_path
    norm_target = norm_target.rstrip("/")
    for title, entries in sections:
        files = [val for key, val in entries if key == "F"]
        for pattern in files:
            if pattern == "*":
                fallback.append((title, entries))
                break
            norm_pattern = pattern.rstrip("/")
            if fnmatch.fnmatch(norm_target, norm_pattern) or norm_target.startswith(
                norm_pattern + "/"
            ):
                specific.append((title, entries))
                break
    return specific if specific else fallback

def main():
    if len(sys.argv) < 2 or sys.argv[1] in ("-h", "--help"):
        print("Usage: scripts/get_maintainer.py <file-path>")
        sys.exit(0 if len(sys.argv) >= 2 else 1)

    target = sys.argv[1]
    sections = parse_maintainers()
    if sections is None:
        print("get_maintainer: MAINTAINERS file not found", file=sys.stderr)
        sys.exit(1)
    matches = find_maintainers(target, sections)

    seen = set()
    for title, entries in matches:
        person = next((val for k, val in entries if k == "P"), "Unknown")
        email = next((val for k, val in entries if k == "M"), "")
        status = next((val for k, val in entries if k == "S"), "")
        key = (title, person, email)
        if key not in seen:
            seen.add(key)
            if email:
                print(f"{person} <{email}> ({title}, {status})")
            else:
                print(f"{person} ({title}, {status})")

if __name__ == "__main__":
    main()
