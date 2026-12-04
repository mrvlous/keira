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

#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

static void print_usage(void) {
    printf("Usage: iw [dev | status | help]\n");
    printf("Displays wireless LAN interface telemetry from /proc/net/wireless.\n");
}

int main(int argc, char **argv) {
    if (argc > 1 && (strcmp(argv[1], "-h") == 0 || strcmp(argv[1], "--help") == 0 ||
                     strcmp(argv[1], "help") == 0)) {
        print_usage();
        return 0;
    }

    int fd = open("/proc/net/wireless", O_RDONLY, 0);
    if (fd < 0) {
        printf("iw: failed to open /proc/net/wireless\n");
        return 1;
    }

    char buf[1024];
    ssize_t n = read(fd, buf, sizeof(buf) - 1);
    close(fd);

    if (n < 0) {
        printf("iw: failed to read wireless telemetry\n");
        return 1;
    }
    buf[n] = '\0';

    if (argc > 1 && strcmp(argv[1], "dev") == 0) {
        if (strstr(buf, "wlan0:") != NULL) {
            printf("phy#0\n\tInterface wlan0\n\ttype managed (802.11n/ath9k)\n");
        } else {
            printf("iw: no wireless hardware detected on PCI/USB bus\n");
        }
        return 0;
    }

    printf("%s", buf);
    return 0;
}
