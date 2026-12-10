#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-2.0-only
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

"""Autoconf C Header Generator for Keira Kernel.

Translates active configuration symbols from .config into
include/generated/autoconf.h preprocessor macros, modeled after
Linux kernel scripts/kconfig.
"""

import os
import re
import sys

def main():
    if len(sys.argv) < 3:
        print("Usage: genheader.py <.config> <autoconf.h>")
        sys.exit(1)

    config_path = sys.argv[1]
    header_path = sys.argv[2]

    if not os.path.exists(config_path):
        print(f"[ERR] Config file not found: {config_path}")
        sys.exit(1)

    os.makedirs(os.path.dirname(header_path), exist_ok=True)

    macros = []
    with open(config_path, "r", encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            if "=" in line:
                key, val = line.split("=", 1)
                key = key.strip()
                val = val.strip()
                if key.startswith("CONFIG_"):
                    if val == "y":
                        macros.append(f"#define {key} 1")
                    elif val.startswith('"') and val.endswith('"'):
                        macros.append(f"#define {key} {val}")
                    else:
                        macros.append(f"#define {key} {val}")

    with open(header_path, "w", encoding="utf-8") as f:
        f.write("/* SPDX-License-Identifier: GPL-2.0-only */\n/*\n")
        f.write(" * Copyright (C) 2026 Moh. Ananda Firmansyah Putra\n *\n")
        f.write(" * Automatically generated file; DO NOT EDIT.\n")
        f.write(" * Keira Kernel Configuration Header\n */\n\n")
        f.write("#ifndef _KEIRA_AUTOCONF_H\n#define _KEIRA_AUTOCONF_H\n\n")
        for m in sorted(macros):
            f.write(f"{m}\n")
        f.write("\n#endif /* _KEIRA_AUTOCONF_H */\n")

    print(f"[KCONFIG] Successfully generated {header_path} ({len(macros)} symbols)")

if __name__ == "__main__":
    main()
