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

# Keira Kernel Master Root Kbuild Manifest
#
# Central entry point for kernel build manifests across architecture trees
# and core static library crates.

# Architecture-specific bootstrap and kernel low-level assembly
include arch/x86/Kbuild

# Hyper-modular Ring 0 static library crates
include crates/Kbuild
