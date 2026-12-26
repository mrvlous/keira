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

#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define TEE_BUF_SIZE 4096
#define TEE_MAX_FILES 32

static void print_usage(void) {
    puts("Usage: tee [OPTION]... [FILE]...");
    puts("");
    puts("Description:");
    puts("  Copy standard input to each FILE, and also to standard output.");
    puts("");
    puts("Options:");
    puts("  -a, --append      append to the given FILEs, do not overwrite");
    puts("  -h, --help        display this help message and exit");
}

static int write_all(int fd, const char *data, size_t len) {
    size_t offset = 0;
    while (offset < len) {
        ssize_t written = write(fd, data + offset, len - offset);
        if (written < 0) {
            if (errno == EINTR) {
                continue;
            }
            return -1;
        }
        if (written == 0) {
            return -1;
        }
        offset += (size_t)written;
    }
    return 0;
}

int main(int argc, char **argv) {
    int opt_append = 0;
    const char *files[TEE_MAX_FILES];
    int file_count = 0;

    for (int i = 1; i < argc; i++) {
        char *arg = argv[i];
        if (strcmp(arg, "-h") == 0 || strcmp(arg, "--help") == 0) {
            print_usage();
            return 0;
        } else if (strcmp(arg, "--") == 0) {
            for (int j = i + 1; j < argc && file_count < TEE_MAX_FILES; j++) {
                files[file_count++] = argv[j];
            }
            break;
        } else if (strcmp(arg, "--append") == 0) {
            opt_append = 1;
        } else if (arg[0] == '-' && arg[1] != '\0') {
            for (const char *p = arg + 1; *p; p++) {
                if (*p == 'a') {
                    opt_append = 1;
                } else {
                    fprintf(stderr, "tee: invalid option -- '%c'\n", *p);
                    return 1;
                }
            }
        } else {
            if (file_count >= TEE_MAX_FILES) {
                fprintf(stderr, "tee: too many output files\n");
                return 1;
            }
            files[file_count++] = arg;
        }
    }

    int fds[TEE_MAX_FILES];
    const char *opened_names[TEE_MAX_FILES];
    int open_count = 0;
    int status = 0;
    int flags = O_WRONLY | O_CREAT | (opt_append ? O_APPEND : O_TRUNC);
    for (int i = 0; i < file_count; i++) {
        int fd = open(files[i], flags, 0644);
        if (fd < 0) {
            fprintf(stderr, "tee: cannot open '%s': ", files[i]);
            if (errno == EACCES) {
                puts("Permission denied");
            } else if (errno == ENOSPC) {
                puts("No space left on device");
            } else {
                puts("I/O error");
            }
            status = 1;
            continue;
        }
        fds[open_count] = fd;
        opened_names[open_count] = files[i];
        open_count++;
    }

    char buf[TEE_BUF_SIZE];
    while (1) {
        ssize_t n = read(STDIN_FILENO, buf, sizeof(buf));
        if (n < 0) {
            if (errno == EINTR) {
                continue;
            }
            fprintf(stderr, "tee: read error\n");
            status = 1;
            break;
        }
        if (n == 0) {
            break;
        }
        if (write_all(STDOUT_FILENO, buf, (size_t)n) != 0) {
            fprintf(stderr, "tee: write error on standard output\n");
            status = 1;
            break;
        }
        for (int i = 0; i < open_count; i++) {
            if (write_all(fds[i], buf, (size_t)n) != 0) {
                fprintf(stderr, "tee: write error on '%s'\n", opened_names[i]);
                status = 1;
            }
        }
    }

    for (int i = 0; i < open_count; i++) {
        close(fds[i]);
    }
    return status;
}
