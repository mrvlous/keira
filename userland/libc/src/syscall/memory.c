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
#include <stdint.h>
#include <sys/mman.h>
#include <sys/syscall.h>

void *sys_mmap(void *addr, size_t length, int prot, int flags, int fd, off_t offset) {
    int64_t ret =
        syscall6(SYS_MMAP, (uint64_t)(uintptr_t)addr, (uint64_t)length, (uint64_t)(uint32_t)prot,
                 (uint64_t)(uint32_t)flags, (uint64_t)(int64_t)fd, (uint64_t)offset);
    if (ret < 0) {
        errno = (int)(-ret);
        return MAP_FAILED;
    }
    return (void *)(uintptr_t)ret;
}

int sys_munmap(void *addr, size_t length) {
    int64_t ret = syscall2(SYS_MUNMAP, (uint64_t)(uintptr_t)addr, (uint64_t)length);
    if (ret < 0) {
        errno = (int)(-ret);
        return -1;
    }
    return 0;
}

int sys_mprotect(void *addr, size_t len, int prot) {
    int64_t ret =
        syscall3(SYS_MPROTECT, (uint64_t)(uintptr_t)addr, (uint64_t)len, (uint64_t)(uint32_t)prot);
    if (ret < 0) {
        errno = (int)(-ret);
        return -1;
    }
    return 0;
}

int sys_madvise(void *addr, size_t length, int advice) {
    int64_t ret = syscall3(SYS_MADVISE, (uint64_t)(uintptr_t)addr, (uint64_t)length,
                           (uint64_t)(uint32_t)advice);
    if (ret < 0) {
        errno = (int)(-ret);
        return -1;
    }
    return 0;
}

int sys_msync(void *addr, size_t length, int flags) {
    int64_t ret =
        syscall3(SYS_MSYNC, (uint64_t)(uintptr_t)addr, (uint64_t)length, (uint64_t)(uint32_t)flags);
    if (ret < 0) {
        errno = (int)(-ret);
        return -1;
    }
    return 0;
}

void *mmap(void *addr, size_t length, int prot, int flags, int fd, off_t offset) {
    return sys_mmap(addr, length, prot, flags, fd, offset);
}

int munmap(void *addr, size_t length) {
    return sys_munmap(addr, length);
}

int mprotect(void *addr, size_t len, int prot) {
    return sys_mprotect(addr, len, prot);
}

int msync(void *addr, size_t length, int flags) {
    return sys_msync(addr, length, flags);
}

int madvise(void *addr, size_t length, int advice) {
    return sys_madvise(addr, length, advice);
}
