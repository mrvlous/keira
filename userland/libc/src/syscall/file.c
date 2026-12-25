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

#include <stdint.h>
#include <sys/syscall.h>
#include <unistd.h>

void sys_print_char(char c) {
    syscall1(SYS_PUTC, (uint64_t)(unsigned char)c);
}

ssize_t sys_read(int fd, void *buf, size_t count) {
    return (ssize_t)syscall3(SYS_READ, (uint64_t)fd, (uint64_t)(uintptr_t)buf, (uint64_t)count);
}

ssize_t sys_write(int fd, const void *buf, size_t count) {
    return (ssize_t)syscall3(SYS_WRITE, (uint64_t)fd, (uint64_t)(uintptr_t)buf, (uint64_t)count);
}

int sys_open(const char *filename, int flags, int mode) {
    (void)mode;
    return (int)syscall2(SYS_OPEN, (uint64_t)(uintptr_t)filename, (uint64_t)flags);
}

int sys_close(int fd) {
    return (int)syscall1(SYS_CLOSE, (uint64_t)fd);
}

off_t sys_lseek(int fd, off_t offset, int whence) {
    return (off_t)syscall3(SYS_LSEEK, (uint64_t)fd, (uint64_t)offset, (uint64_t)whence);
}

int sys_chdir(const char *path) {
    return (int)syscall1(SYS_CHDIR, (uint64_t)(uintptr_t)path);
}

ssize_t sys_getcwd(char *buf, size_t size) {
    return (ssize_t)syscall2(SYS_GETCWD, (uint64_t)(uintptr_t)buf, (uint64_t)size);
}

int sys_sync(void) {
    return (int)syscall0(SYS_SYNC);
}

int sys_fsync(int fd) {
    return (int)syscall1(SYS_FSYNC, (uint64_t)fd);
}

int sys_dup(int oldfd) {
    return (int)syscall1(SYS_DUP, (uint64_t)oldfd);
}

int sys_dup2(int oldfd, int newfd) {
    return (int)syscall2(SYS_DUP2, (uint64_t)oldfd, (uint64_t)newfd);
}

int sys_getdents(int fd, void *dirp, size_t count) {
    return (int)syscall3(SYS_GETDENTS, (uint64_t)fd, (uint64_t)(uintptr_t)dirp, (uint64_t)count);
}

int sys_unlink(const char *pathname) {
    return (int)syscall1(SYS_UNLINK, (uint64_t)(uintptr_t)pathname);
}

int sys_mkdir(const char *pathname, mode_t mode) {
    return (int)syscall2(SYS_MKDIR, (uint64_t)(uintptr_t)pathname, (uint64_t)mode);
}

int sys_symlink(const char *target, const char *linkpath) {
    return (int)syscall2(SYS_SYMLINK, (uint64_t)(uintptr_t)target, (uint64_t)(uintptr_t)linkpath);
}

int sys_link(const char *oldpath, const char *newpath) {
    return (int)syscall2(SYS_LINK, (uint64_t)(uintptr_t)oldpath, (uint64_t)(uintptr_t)newpath);
}

ssize_t sys_readlink(const char *pathname, char *buf, size_t bufsiz) {
    return (ssize_t)syscall3(SYS_READLINK, (uint64_t)(uintptr_t)pathname, (uint64_t)(uintptr_t)buf,
                             (uint64_t)bufsiz);
}

int sys_mount(const char *source, const char *target, const char *filesystemtype,
              unsigned long mountflags, const void *data) {
    return (int)syscall5(SYS_MOUNT, (uint64_t)(uintptr_t)source, (uint64_t)(uintptr_t)target,
                         (uint64_t)(uintptr_t)filesystemtype, (uint64_t)mountflags,
                         (uint64_t)(uintptr_t)data);
}

int sys_umount(const char *target) {
    return (int)syscall2(SYS_UMOUNT, (uint64_t)(uintptr_t)target, 0);
}

int sys_umount2(const char *target, int flags) {
    return (int)syscall2(SYS_UMOUNT, (uint64_t)(uintptr_t)target, (uint64_t)flags);
}

int mount(const char *source, const char *target, const char *filesystemtype,
          unsigned long mountflags, const void *data) {
    return sys_mount(source, target, filesystemtype, mountflags, data);
}

int umount(const char *target) {
    return sys_umount(target);
}

int umount2(const char *target, int flags) {
    return sys_umount2(target, flags);
}

int sys_chmod(const char *pathname, mode_t mode) {
    return (int)syscall2(SYS_CHMOD, (uint64_t)(uintptr_t)pathname, (uint64_t)mode);
}

int sys_chown(const char *pathname, uid_t owner, gid_t group) {
    return (int)syscall3(SYS_CHOWN, (uint64_t)(uintptr_t)pathname, (uint64_t)owner,
                         (uint64_t)group);
}

int sys_stat(const char *pathname, struct stat *statbuf) {
    return (int)syscall2(SYS_STAT, (uint64_t)(uintptr_t)pathname, (uint64_t)(uintptr_t)statbuf);
}

int sys_fstat(int fd, struct stat *statbuf) {
    return (int)syscall2(SYS_FSTAT, (uint64_t)fd, (uint64_t)(uintptr_t)statbuf);
}

int sys_poll(void *fds, unsigned int nfds, int timeout) {
    return (int)syscall3(SYS_POLL, (uint64_t)(uintptr_t)fds, (uint64_t)nfds,
                         (uint64_t)(int64_t)timeout);
}

int sys_select(int nfds, void *readfds, void *writefds, void *exceptfds, void *timeout) {
    return (int)syscall5(SYS_SELECT, (uint64_t)nfds, (uint64_t)(uintptr_t)readfds,
                         (uint64_t)(uintptr_t)writefds, (uint64_t)(uintptr_t)exceptfds,
                         (uint64_t)(uintptr_t)timeout);
}

long sys_syslog(int type, char *bufp, int len) {
    return (long)syscall3(SYS_SYSLOG, (uint64_t)(int64_t)type, (uint64_t)(uintptr_t)bufp,
                          (uint64_t)(int64_t)len);
}
