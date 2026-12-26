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

#define SORT_CHUNK_SIZE 4096
#define SORT_INIT_DATA 1024
#define SORT_INIT_LINES 64

static int opt_reverse = 0;
static int opt_numeric = 0;
static int opt_unique = 0;

static void print_usage(void) {
    puts("Usage: sort [OPTION]... [FILE]...");
    puts("");
    puts("Description:");
    puts("  Write sorted concatenation of all FILE(s) to standard output.");
    puts("  With no FILE, or when FILE is -, read standard input.");
    puts("");
    puts("Options:");
    puts("  -n, --numeric-sort  compare according to string numerical value");
    puts("  -r, --reverse       reverse the result of comparisons");
    puts("  -u, --unique        output only the first of an equal run");
    puts("  -o, --output=FILE   write result to FILE instead of standard output");
    puts("  -h, --help          display this help message and exit");
}

typedef struct {
    char *data;
    size_t len;
    size_t cap;
} SortBuffer;

static int buffer_reserve(SortBuffer *buf, size_t extra) {
    if (buf->len + extra + 1 <= buf->cap) {
        return 0;
    }
    size_t new_cap = buf->cap ? buf->cap : SORT_INIT_DATA;
    while (new_cap < buf->len + extra + 1) {
        if (new_cap > (size_t)-1 / 2) {
            return -1;
        }
        new_cap *= 2;
    }
    char *grown = (char *)realloc(buf->data, new_cap);
    if (!grown) {
        return -1;
    }
    buf->data = grown;
    buf->cap = new_cap;
    return 0;
}

static int buffer_append(SortBuffer *buf, const char *src, size_t len) {
    if (buffer_reserve(buf, len) != 0) {
        return -1;
    }
    memcpy(buf->data + buf->len, src, len);
    buf->len += len;
    buf->data[buf->len] = '\0';
    return 0;
}

static int read_fd_into(SortBuffer *buf, int fd, const char *name) {
    char chunk[SORT_CHUNK_SIZE];
    while (1) {
        ssize_t n = read(fd, chunk, sizeof(chunk));
        if (n < 0) {
            if (errno == EINTR) {
                continue;
            }
            fprintf(stderr, "sort: %s: read error\n", name);
            return -1;
        }
        if (n == 0) {
            break;
        }
        if (buffer_append(buf, chunk, (size_t)n) != 0) {
            fprintf(stderr, "sort: out of memory\n");
            return -1;
        }
    }
    return 0;
}

static int read_source(SortBuffer *buf, const char *path) {
    if (strcmp(path, "-") == 0) {
        return read_fd_into(buf, STDIN_FILENO, "standard input");
    }
    int fd = open(path, O_RDONLY, 0);
    if (fd < 0) {
        fprintf(stderr, "sort: cannot open '%s': ", path);
        if (errno == ENOENT) {
            puts("No such file or directory");
        } else if (errno == EACCES) {
            puts("Permission denied");
        } else {
            puts("I/O error");
        }
        return -1;
    }
    int status = read_fd_into(buf, fd, path);
    close(fd);
    return status;
}

static long long parse_number(const char *line) {
    const char *p = line;
    while (*p == ' ' || *p == '\t') {
        p++;
    }
    int negative = 0;
    if (*p == '-' || *p == '+') {
        negative = (*p == '-');
        p++;
    }
    long long value = 0;
    while (*p >= '0' && *p <= '9') {
        value = value * 10 + (*p - '0');
        p++;
    }
    return negative ? -value : value;
}

static int lines_equal(const char *sa, const char *sb) {
    if (opt_numeric) {
        return parse_number(sa) == parse_number(sb);
    }
    return strcmp(sa, sb) == 0;
}

static int compare_lines(const void *a, const void *b) {
    const char *sa = *(const char *const *)a;
    const char *sb = *(const char *const *)b;
    int cmp;
    if (opt_numeric) {
        long long na = parse_number(sa);
        long long nb = parse_number(sb);
        if (na < nb) {
            cmp = -1;
        } else if (na > nb) {
            cmp = 1;
        } else {
            cmp = strcmp(sa, sb);
        }
    } else {
        cmp = strcmp(sa, sb);
    }
    return opt_reverse ? -cmp : cmp;
}

static int split_lines(SortBuffer *buf, char ***out_lines, size_t *out_count) {
    size_t cap = SORT_INIT_LINES;
    size_t count = 0;
    char **lines = (char **)malloc(cap * sizeof(char *));
    if (!lines) {
        return -1;
    }
    if (buf->len == 0) {
        *out_lines = lines;
        *out_count = 0;
        return 0;
    }
    if (buffer_reserve(buf, 1) != 0) {
        free(lines);
        return -1;
    }
    buf->data[buf->len] = '\0';

    char *start = buf->data;
    char *end = buf->data + buf->len;
    while (start < end) {
        char *newline = strchr(start, '\n');
        if (count == cap) {
            size_t new_cap = cap * 2;
            char **grown = (char **)realloc(lines, new_cap * sizeof(char *));
            if (!grown) {
                free(lines);
                return -1;
            }
            lines = grown;
            cap = new_cap;
        }
        lines[count++] = start;
        if (newline) {
            *newline = '\0';
            start = newline + 1;
        } else {
            break;
        }
    }
    *out_lines = lines;
    *out_count = count;
    return 0;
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
    const char *output_path = NULL;
    const char *files[32];
    int file_count = 0;

    for (int i = 1; i < argc; i++) {
        char *arg = argv[i];
        if (strcmp(arg, "-h") == 0 || strcmp(arg, "--help") == 0) {
            print_usage();
            return 0;
        } else if (strcmp(arg, "--") == 0) {
            for (int j = i + 1; j < argc && file_count < 32; j++) {
                files[file_count++] = argv[j];
            }
            break;
        } else if (strcmp(arg, "--numeric-sort") == 0) {
            opt_numeric = 1;
        } else if (strcmp(arg, "--reverse") == 0) {
            opt_reverse = 1;
        } else if (strcmp(arg, "--unique") == 0) {
            opt_unique = 1;
        } else if (strncmp(arg, "--output=", 9) == 0) {
            output_path = arg + 9;
        } else if (strcmp(arg, "-o") == 0 || strcmp(arg, "--output") == 0) {
            if (i + 1 >= argc) {
                puts("sort: option requires an argument -- 'o'");
                return 2;
            }
            output_path = argv[++i];
        } else if (arg[0] == '-' && arg[1] != '\0') {
            for (const char *p = arg + 1; *p; p++) {
                if (*p == 'n') {
                    opt_numeric = 1;
                } else if (*p == 'r') {
                    opt_reverse = 1;
                } else if (*p == 'u') {
                    opt_unique = 1;
                } else if (*p == 'o') {
                    if (p[1] != '\0') {
                        output_path = p + 1;
                    } else if (i + 1 < argc) {
                        output_path = argv[++i];
                    } else {
                        puts("sort: option requires an argument -- 'o'");
                        return 2;
                    }
                    break;
                } else {
                    fprintf(stderr, "sort: invalid option -- '%c'\n", *p);
                    return 2;
                }
            }
        } else {
            if (file_count >= 32) {
                fprintf(stderr, "sort: too many input files\n");
                return 2;
            }
            files[file_count++] = arg;
        }
    }

    if (file_count == 0) {
        if (isatty(STDIN_FILENO)) {
            puts("Usage: sort [OPTION]... [FILE]...");
            puts("Try 'sort --help' for more information.");
            return 2;
        }
        files[file_count++] = "-";
    }

    SortBuffer buf = {NULL, 0, 0};
    int status = 0;
    for (int i = 0; i < file_count; i++) {
        if (read_source(&buf, files[i]) != 0) {
            status = 2;
        }
    }
    if (status != 0) {
        free(buf.data);
        return status;
    }

    char **lines = NULL;
    size_t line_count = 0;
    if (split_lines(&buf, &lines, &line_count) != 0) {
        puts("sort: out of memory");
        free(buf.data);
        return 2;
    }
    if (line_count > 1) {
        qsort(lines, line_count, sizeof(char *), compare_lines);
    }

    int out_fd = STDOUT_FILENO;
    if (output_path) {
        out_fd = open(output_path, O_WRONLY | O_CREAT | O_TRUNC, 0644);
        if (out_fd < 0) {
            fprintf(stderr, "sort: cannot open '%s' for writing\n", output_path);
            free(lines);
            free(buf.data);
            return 2;
        }
    }

    const char *previous = NULL;
    for (size_t i = 0; i < line_count; i++) {
        if (opt_unique && previous && lines_equal(previous, lines[i])) {
            continue;
        }
        if (write_all(out_fd, lines[i], strlen(lines[i])) != 0 || write_all(out_fd, "\n", 1) != 0) {
            fprintf(stderr, "sort: write error\n");
            status = 2;
            break;
        }
        previous = lines[i];
    }

    if (output_path) {
        close(out_fd);
    }
    free(lines);
    free(buf.data);
    return status;
}
