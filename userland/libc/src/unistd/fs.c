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
#include <stddef.h>
#include <syscall.h>
#include <unistd.h>

int access(const char *pathname, int mode) {
    (void)mode;
    if (!pathname) {
        errno = EINVAL;
        return -1;
    }
    int fd = open(pathname, O_RDONLY, 0);
    if (fd < 0) {
        return -1;
    }
    close(fd);
    return 0;
}

int unlink(const char *pathname) {
    if (!pathname) {
        errno = EINVAL;
        return -1;
    }
    int ret = sys_unlink(pathname);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return 0;
}

int rmdir(const char *pathname) {
    if (!pathname) {
        errno = EINVAL;
        return -1;
    }
    int ret = sys_unlink(pathname);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return 0;
}

int symlink(const char *target, const char *linkpath) {
    if (!target || !linkpath) {
        errno = EINVAL;
        return -1;
    }
    int ret = sys_symlink(target, linkpath);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return 0;
}

int link(const char *oldpath, const char *newpath) {
    if (!oldpath || !newpath) {
        errno = EINVAL;
        return -1;
    }
    int ret = sys_link(oldpath, newpath);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return 0;
}

ssize_t readlink(const char *pathname, char *buf, size_t bufsiz) {
    if (!pathname || !buf || bufsiz == 0) {
        errno = EINVAL;
        return -1;
    }
    ssize_t ret = sys_readlink(pathname, buf, bufsiz);
    if (ret < 0) {
        errno = (int)-ret;
        return -1;
    }
    return ret;
}

int chdir(const char *path) {
    int ret = sys_chdir(path);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return 0;
}

char *getcwd(char *buf, size_t size) {
    if (!buf || size == 0) {
        errno = EINVAL;
        return NULL;
    }
    ssize_t ret = sys_getcwd(buf, size);
    if (ret < 0) {
        errno = (int)-ret;
        return NULL;
    }
    if ((size_t)ret < size) {
        buf[ret] = '\0';
    } else {
        buf[size - 1] = '\0';
    }
    return buf;
}
