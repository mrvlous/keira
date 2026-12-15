/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Copyright (C) 2026 Moh. Ananda Firmansyah Putra
 *
 * This program is free software; you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation; version 2 of the License.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
 * GNU General Public License for more details.
 */

#include "sysinfo.h"

#include <stdio.h>
#include <string.h>

static void print_usage(void) {
    puts("Usage: sysinfo [OPTIONS]");
    puts("");
    puts("Description:");
    puts("  Display Ring 3 system architecture, kernel version and uptime.");
    puts("");
    puts("Options:");
    puts("  -h, --help  Display this help reference and exit");
}

int main(int argc, char **argv) {
    for (int i = 1; i < argc; i++) {
        if (strcmp(argv[i], "-h") == 0 || strcmp(argv[i], "--help") == 0) {
            print_usage();
            return 0;
        }
        if (argv[i][0] == '-' && argv[i][1] != '\0') {
            fprintf(stderr, "sysinfo: invalid option '%s'\n", argv[i]);
            return 1;
        }
    }

    puts("Keira Ring 3 Diagnostic Utility (sysinfo)");

    if (display_system_info() != 0) {
        puts("[FAIL] Unable to query system metrics.");
        return 1;
    }

    puts("[OK] System info query completed successfully.");
    return 0;
}
