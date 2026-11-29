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
#include <poll.h>
#include <sys/select.h>
#include <sys/stat.h>
#include <syscall.h>
#include <unistd.h>

ssize_t read(int fd, void *buf, size_t count) {
    size_t chunk = (count > 0x7FFF0000U) ? 0x7FFF0000U : count;
    int ret = sys_read(fd, (char *)buf, (int)chunk);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return (ssize_t)ret;
}

ssize_t write(int fd, const void *buf, size_t count) {
    size_t chunk = (count > 0x7FFF0000U) ? 0x7FFF0000U : count;
    int ret = sys_write(fd, (const char *)buf, (int)chunk);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return (ssize_t)ret;
}

int open(const char *pathname, int flags, mode_t mode) {
    int ret = sys_open(pathname, flags, (int)mode);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return ret;
}

int close(int fd) {
    int ret = sys_close(fd);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return 0;
}

off_t lseek(int fd, off_t offset, int whence) {
    off_t ret = sys_lseek(fd, offset, whence);
    if (ret < 0) {
        errno = (int)-ret;
        return -1;
    }
    return ret;
}

int dup(int oldfd) {
    int ret = sys_dup(oldfd);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return ret;
}

int dup2(int oldfd, int newfd) {
    int ret = sys_dup2(oldfd, newfd);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return ret;
}

int sync(void) {
    int ret = sys_sync();
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return 0;
}

int fsync(int fd) {
    int ret = sys_fsync(fd);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return 0;
}

int isatty(int fd) {
    if (fd < 0) {
        errno = EBADF;
        return 0;
    }
    struct stat st;
    if (fstat(fd, &st) < 0) {
        return 0;
    }
    if (S_ISCHR(st.st_mode)) {
        return 1;
    }
    errno = ENOTTY;
    return 0;
}

int poll(struct pollfd *fds, nfds_t nfds, int timeout) {
    int ret = sys_poll((void *)fds, (unsigned int)nfds, timeout);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return ret;
}

int select(int nfds, fd_set *readfds, fd_set *writefds, fd_set *exceptfds,
           struct timeval *timeout) {
    int ret =
        sys_select(nfds, (void *)readfds, (void *)writefds, (void *)exceptfds, (void *)timeout);
    if (ret < 0) {
        errno = -ret;
        return -1;
    }
    return ret;
}
