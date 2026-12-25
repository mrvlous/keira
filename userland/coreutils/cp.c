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

#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#define CP_BUF_SIZE 1024
#define CP_PATH_MAX 256
#define CP_MAX_DEPTH 32

static void print_usage(void) {
    puts("Usage: cp [OPTION]... SOURCE... DEST");
    puts("");
    puts("Description:");
    puts("  Copy SOURCE to DEST, or multiple SOURCE(s) to DIRECTORY.");
    puts("");
    puts("Options:");
    puts("  -r, -R, --recursive   copy directories recursively");
    puts("  -f, --force           remove existing destination files before copy");
    puts("  -n, --no-clobber      do not overwrite an existing file");
    puts("  -p, --preserve        preserve mode bits on copied files and directories");
    puts("  -v, --verbose         explain what is being done");
    puts("  -h, --help            display this help message and exit");
}

static const char *errno_text(int err) {
    switch (err) {
    case ENOENT:
        return "No such file or directory";
    case EACCES:
        return "Permission denied";
    case EEXIST:
        return "File exists";
    case ENOTDIR:
        return "Not a directory";
    case EISDIR:
        return "Is a directory";
    case ENOTEMPTY:
        return "Directory not empty";
    case ENOSPC:
        return "No space left on device";
    case ENAMETOOLONG:
        return "File name too long";
    case EMFILE:
        return "Too many open files";
    case EROFS:
        return "Read-only file system";
    default:
        return "I/O error";
    }
}

static void cp_error(const char *action, const char *path) {
    fprintf(stderr, "cp: %s '%s': %s\n", action, path, errno_text(errno));
}

static int extract_basename(const char *path, char *out, size_t out_size) {
    size_t len = strlen(path);
    while (len > 1 && path[len - 1] == '/') {
        len--;
    }
    if (len == 1 && path[0] == '/') {
        return -1;
    }
    size_t start = 0;
    for (size_t i = 0; i < len; i++) {
        if (path[i] == '/') {
            start = i + 1;
        }
    }
    size_t blen = len - start;
    if (blen == 0 || blen >= out_size) {
        return -1;
    }
    memcpy(out, path + start, blen);
    out[blen] = '\0';
    return 0;
}

static int join_path(char *out, size_t out_size, const char *dir, const char *name) {
    size_t dlen = strlen(dir);
    int written;
    if (dlen > 0 && dir[dlen - 1] == '/') {
        written = snprintf(out, out_size, "%s%s", dir, name);
    } else {
        written = snprintf(out, out_size, "%s/%s", dir, name);
    }
    return (written > 0 && (size_t)written < out_size) ? 0 : -1;
}

static int is_symlink_path(const char *path) {
    char probe[2];
    return readlink(path, probe, sizeof(probe)) >= 0;
}

static int read_link_target(const char *path, char *out, size_t out_size) {
    if (out_size < 2) {
        return -1;
    }
    char tmp[CP_PATH_MAX];
    memset(tmp, 0, sizeof(tmp));
    ssize_t n = readlink(path, tmp, sizeof(tmp) - 1);
    if (n < 0 || (size_t)n >= sizeof(tmp) - 1) {
        return -1;
    }
    if (snprintf(out, out_size, "%s", tmp) < 0) {
        return -1;
    }
    return 0;
}

static int path_is_descendant(const char *parent, const char *child) {
    size_t plen = strlen(parent);
    while (plen > 1 && parent[plen - 1] == '/') {
        plen--;
    }
    if (strncmp(parent, child, plen) != 0) {
        return 0;
    }
    return child[plen] == '/';
}

static int cp_copy_file(const char *src, const char *dst, int preserve, int force, int no_clobber) {
    struct stat st;
    if (stat(src, &st) != 0) {
        cp_error("cannot stat", src);
        return 1;
    }
    if (!S_ISREG(st.st_mode)) {
        fprintf(stderr, "cp: cannot copy '%s': Not a regular file\n", src);
        return 1;
    }

    struct stat dst_st;
    int dst_exists = 0;
    if (stat(dst, &dst_st) == 0) {
        dst_exists = 1;
        if (strcmp(src, dst) == 0) {
            fprintf(stderr, "cp: '%s' and '%s' are the same file\n", src, dst);
            return 1;
        }
        if (S_ISDIR(dst_st.st_mode)) {
            fprintf(stderr, "cp: cannot overwrite directory '%s' with non-directory\n", dst);
            return 1;
        }
        if (no_clobber) {
            return 0;
        }
        if (force) {
            unlink(dst);
        }
    } else if (errno != ENOENT) {
        cp_error("cannot stat", dst);
        return 1;
    }

    int in_fd = open(src, O_RDONLY, 0);
    if (in_fd < 0) {
        cp_error("cannot open", src);
        return 1;
    }

    int out_fd = open(dst, O_WRONLY | O_CREAT | O_TRUNC, 0644);
    if (out_fd < 0) {
        cp_error("cannot create", dst);
        close(in_fd);
        return 1;
    }

    char buf[CP_BUF_SIZE];
    int status = 0;
    while (1) {
        ssize_t n = read(in_fd, buf, sizeof(buf));
        if (n < 0) {
            if (errno == EINTR) {
                continue;
            }
            cp_error("read error", src);
            status = 1;
            break;
        }
        if (n == 0) {
            break;
        }

        ssize_t offset = 0;
        while (offset < n) {
            ssize_t written = write(out_fd, buf + offset, (size_t)(n - offset));
            if (written < 0) {
                if (errno == EINTR) {
                    continue;
                }
                cp_error("write error", dst);
                status = 1;
                break;
            }
            if (written == 0) {
                fprintf(stderr, "cp: write error '%s': No space left on device\n", dst);
                status = 1;
                break;
            }
            offset += written;
        }
        if (status != 0) {
            break;
        }
    }

    close(in_fd);
    if (close(out_fd) != 0 && status == 0) {
        cp_error("write error", dst);
        status = 1;
    }
    if (status == 0 && preserve) {
        if (chmod(dst, st.st_mode & 07777) != 0) {
            cp_error("failed to preserve mode for", dst);
            status = 1;
        }
    }
    if (status != 0 && !dst_exists) {
        unlink(dst);
    }
    return status;
}

static int cp_copy_tree(const char *src, const char *dst, int recursive, int force, int no_clobber,
                        int preserve, int depth) {
    if (depth > CP_MAX_DEPTH) {
        fprintf(stderr, "cp: directory nesting too deep: '%s'\n", src);
        return 1;
    }

    struct stat st;
    if (stat(src, &st) != 0) {
        cp_error("cannot stat", src);
        return 1;
    }
    if (!S_ISDIR(st.st_mode)) {
        return cp_copy_file(src, dst, preserve, force, no_clobber);
    }
    if (!recursive) {
        fprintf(stderr, "cp: omitting directory '%s'\n", src);
        return 1;
    }
    if (path_is_descendant(src, dst)) {
        fprintf(stderr, "cp: cannot copy a directory '%s' into itself '%s'\n", src, dst);
        return 1;
    }

    struct stat dst_st;
    if (stat(dst, &dst_st) == 0) {
        if (!S_ISDIR(dst_st.st_mode)) {
            fprintf(stderr, "cp: cannot overwrite non-directory '%s' with directory '%s'\n", dst,
                    src);
            return 1;
        }
    } else if (errno == ENOENT) {
        mode_t mode = preserve ? (st.st_mode & 07777) : 0755;
        if (mkdir(dst, mode) != 0) {
            cp_error("cannot create directory", dst);
            return 1;
        }
        if (preserve && chmod(dst, mode) != 0) {
            cp_error("failed to preserve mode for", dst);
            return 1;
        }
    } else {
        cp_error("cannot stat", dst);
        return 1;
    }

    DIR *dir = opendir(src);
    if (!dir) {
        cp_error("cannot open directory", src);
        return 1;
    }

    int status = 0;
    struct dirent *ent;
    while ((ent = readdir(dir)) != NULL) {
        if (strcmp(ent->d_name, ".") == 0 || strcmp(ent->d_name, "..") == 0) {
            continue;
        }
        char src_child[CP_PATH_MAX];
        char dst_child[CP_PATH_MAX];
        if (join_path(src_child, sizeof(src_child), src, ent->d_name) != 0 ||
            join_path(dst_child, sizeof(dst_child), dst, ent->d_name) != 0) {
            fprintf(stderr, "cp: path too long: %s/%s\n", src, ent->d_name);
            status = 1;
            continue;
        }
        if (is_symlink_path(src_child)) {
            char link_target[CP_PATH_MAX];
            if (read_link_target(src_child, link_target, sizeof(link_target)) != 0) {
                fprintf(stderr, "cp: cannot read symbolic link '%s'\n", src_child);
                status = 1;
                continue;
            }
            if (no_clobber && stat(dst_child, &dst_st) == 0) {
                continue;
            }
            unlink(dst_child);
            if (symlink(link_target, dst_child) != 0) {
                cp_error("cannot create symbolic link", dst_child);
                status = 1;
            }
            continue;
        }
        if (cp_copy_tree(src_child, dst_child, recursive, force, no_clobber, preserve, depth + 1) !=
            0) {
            status = 1;
        }
    }
    closedir(dir);
    return status;
}

int main(int argc, char **argv) {
    int recursive = 0;
    int force = 0;
    int no_clobber = 0;
    int preserve = 0;
    int verbose = 0;
    const char *operands[34];
    int operand_count = 0;

    for (int i = 1; i < argc; i++) {
        char *arg = argv[i];
        if (strcmp(arg, "-h") == 0 || strcmp(arg, "--help") == 0) {
            print_usage();
            return 0;
        } else if (strcmp(arg, "--recursive") == 0) {
            recursive = 1;
        } else if (strcmp(arg, "--force") == 0) {
            force = 1;
        } else if (strcmp(arg, "--no-clobber") == 0) {
            no_clobber = 1;
        } else if (strcmp(arg, "--preserve") == 0) {
            preserve = 1;
        } else if (strcmp(arg, "--verbose") == 0) {
            verbose = 1;
        } else if (arg[0] == '-' && arg[1] != '\0') {
            for (const char *p = arg + 1; *p; p++) {
                if (*p == 'r' || *p == 'R') {
                    recursive = 1;
                } else if (*p == 'f') {
                    force = 1;
                } else if (*p == 'n') {
                    no_clobber = 1;
                } else if (*p == 'p') {
                    preserve = 1;
                } else if (*p == 'v') {
                    verbose = 1;
                } else if (*p == 'h') {
                    print_usage();
                    return 0;
                } else {
                    fprintf(stderr, "cp: unrecognized option '%s'\n", arg);
                    fprintf(stderr, "Try 'cp --help' for more information.\n");
                    return 1;
                }
            }
        } else {
            if (operand_count < 32) {
                operands[operand_count++] = arg;
            }
        }
    }

    if (operand_count < 2) {
        fprintf(stderr, "cp: missing destination file operand\n");
        fprintf(stderr, "Try 'cp --help' for more information.\n");
        return 1;
    }

    const char *dest = operands[operand_count - 1];
    struct stat dest_st;
    int dest_is_dir = (stat(dest, &dest_st) == 0 && S_ISDIR(dest_st.st_mode));
    if (operand_count > 2 && !dest_is_dir) {
        fprintf(stderr, "cp: target '%s' is not a directory\n", dest);
        return 1;
    }

    int exit_status = 0;
    for (int i = 0; i < operand_count - 1; i++) {
        const char *src = operands[i];
        char target[CP_PATH_MAX];
        const char *dst = dest;
        if (dest_is_dir) {
            char base[CP_PATH_MAX];
            if (extract_basename(src, base, sizeof(base)) != 0 ||
                join_path(target, sizeof(target), dest, base) != 0) {
                fprintf(stderr, "cp: path too long: '%s'\n", src);
                exit_status = 1;
                continue;
            }
            dst = target;
        }
        if (strcmp(src, dst) == 0) {
            fprintf(stderr, "cp: '%s' and '%s' are the same file\n", src, dst);
            exit_status = 1;
            continue;
        }
        if (cp_copy_tree(src, dst, recursive, force, no_clobber, preserve, 0) != 0) {
            exit_status = 1;
        } else if (verbose) {
            printf("'%s' -> '%s'\n", src, dst);
        }
    }

    return exit_status;
}
