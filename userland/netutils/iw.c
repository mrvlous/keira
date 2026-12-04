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
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <unistd.h>

#define SIOCSIWSCAN 0x8B18UL
#define SIOCSIWESSID 0x8B1AUL
#define SIOCGIWESSID 0x8B1BUL

struct wifi_connect_req {
    uint8_t ssid[32];
    uint8_t ssid_len;
    uint8_t psk[64];
    uint8_t psk_len;
};

static void print_usage(void) {
    printf("Usage: iw [dev | status | scan | connect <ssid> [psk] | disconnect | help]\n");
    printf("Displays and controls wireless LAN interface telemetry via /proc/net/wireless.\n");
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

    if (argc > 1 && strcmp(argv[1], "scan") == 0) {
        int dummy = 0;
        if (ioctl(fd, SIOCSIWSCAN, &dummy) < 0) {
            printf("iw: wireless scan failed\n");
            close(fd);
            return 1;
        }
        printf("iw: 802.11 active scan triggered on wlan0\n");
        close(fd);
        return 0;
    }

    if (argc > 1 && strcmp(argv[1], "connect") == 0) {
        if (argc < 3) {
            printf("Usage: iw connect <ssid> [passphrase]\n");
            close(fd);
            return 1;
        }
        struct wifi_connect_req req;
        memset(&req, 0, sizeof(req));
        size_t slen = strlen(argv[2]);
        if (slen > 32) {
            slen = 32;
        }
        memcpy(req.ssid, argv[2], slen);
        req.ssid_len = (uint8_t)slen;
        if (argc >= 4) {
            size_t plen = strlen(argv[3]);
            if (plen > 64) {
                plen = 64;
            }
            memcpy(req.psk, argv[3], plen);
            req.psk_len = (uint8_t)plen;
        }
        if (ioctl(fd, SIOCSIWESSID, &req) < 0) {
            printf("iw: failed to associate with '%s' (no hardware or invalid PSK)\n", argv[2]);
            close(fd);
            return 1;
        }
        printf("iw: associated wlan0 with '%s'\n", argv[2]);
        close(fd);
        return 0;
    }

    if (argc > 1 && strcmp(argv[1], "disconnect") == 0) {
        int dummy = 0;
        ioctl(fd, SIOCGIWESSID, &dummy);
        printf("iw: wlan0 disconnected\n");
        close(fd);
        return 0;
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
            printf("phy#0\n\tInterface wlan0\n\ttype managed (802.11n/iwlwifi-ath9k)\n");
        } else {
            printf("iw: no wireless hardware detected on PCI/USB bus\n");
        }
        return 0;
    }

    printf("%s", buf);
    return 0;
}
