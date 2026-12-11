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

#include "common.h"
#include "symbols.h"

char global_names[MAX_GLOBALS * 32];
int global_offsets[MAX_GLOBALS];
int global_sizes[MAX_GLOBALS];
int global_is_array[MAX_GLOBALS];
int global_count = 0;

int lookup_global(const char *name) {
    int i = 0;
    while (i < global_count) {
        if (k_strcmp(global_names + i * 32, name) == 0) {
            return global_offsets[i];
        }
        i++;
    }
    return -1;
}

int is_global_array(const char *name) {
    int i = 0;
    while (i < global_count) {
        if (k_strcmp(global_names + i * 32, name) == 0) {
            return global_is_array[i];
        }
        i++;
    }
    return 0;
}

static int add_global_internal(const char *name, int size, int is_arr) {
    int offset = lookup_global(name);
    if (offset != -1)
        return offset;

    if (global_count >= MAX_GLOBALS) {
        error_msg("Global symbol table overflow");
        return -1;
    }

    if (size <= 0 || size > MAX_DATA_SIZE) {
        error_msg("Invalid global variable size");
        return -1;
    }

    /* Align to 8 bytes for quadwords */
    if (size >= 8 && (data_idx % 8) != 0) {
        data_idx += (8 - (data_idx % 8));
    } else if (size >= 4 && (data_idx % 4) != 0) {
        data_idx += (4 - (data_idx % 4));
    }

    if (data_idx + size > MAX_DATA_SIZE) {
        error_msg("Data segment overflow");
        return -1;
    }

    int current_offset = data_idx;
    data_idx += size;

    int nlen = k_strlen(name);
    if (nlen > 31)
        nlen = 31;
    k_memcpy(global_names + global_count * 32, name, nlen);
    global_names[global_count * 32 + nlen] = '\0';
    global_offsets[global_count] = current_offset;
    global_sizes[global_count] = size;
    global_is_array[global_count] = is_arr;
    global_count++;
    return current_offset;
}

int add_global(const char *name, int size) {
    return add_global_internal(name, size, 0);
}

int add_global_array(const char *name, int size) {
    return add_global_internal(name, size, 1);
}
