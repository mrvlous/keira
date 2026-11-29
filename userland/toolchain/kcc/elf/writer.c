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
#include "elf.h"
#include "symbols.h"

#include <syscall.h>

static void write_zero_padding(int fd, unsigned long count) {
    char pad_buf[256];
    k_memset(pad_buf, 0, sizeof(pad_buf));
    while (count > 0) {
        unsigned long chunk = count > sizeof(pad_buf) ? sizeof(pad_buf) : count;
        sys_write(fd, pad_buf, chunk);
        count -= chunk;
    }
}

int write_elf_executable(const char *output_path) {
    int main_offset = lookup_function("main");
    if (main_offset == 0 - 1) {
        print_str("Error: main function not defined\n");
        return -1;
    }

    unsigned long final_code_size = (unsigned long)code_idx;
    unsigned long final_data_size = (unsigned long)data_idx;
    int has_data = final_data_size > 0;
#if defined(__i386__) || defined(__i686__)
    unsigned long base_vaddr = 0x01000000;
#else
    unsigned long base_vaddr = 0x40000000;
#endif

#if defined(__i386__) || defined(__i686__)
    unsigned short phnum = has_data ? 2 : 1;
    unsigned long headers_size = 52 + (unsigned long)phnum * 32;
    unsigned long text_start_vaddr = base_vaddr + headers_size;
    unsigned long text_end = headers_size + final_code_size;
    unsigned long code_padded = (text_end + 4095UL) & ~4095UL;
    unsigned long data_start_vaddr = base_vaddr + code_padded;

    /* Patch global variables virtual addresses in code segment */
    int i = 0;
    while (i < val_patch_count) {
        int patch_address = val_patch_addresses[i];
        int offset = val_patch_offsets[i];
        unsigned int target_vaddr = (unsigned int)(data_start_vaddr + (unsigned long)offset);
        k_memcpy((char *)(code_buf + patch_address), (char *)&target_vaddr, 4);
        i = i + 1;
    }

    char header_buf[116];
    k_memset(header_buf, 0, sizeof(header_buf));

    /* e_ident: \x7FELF, ELFCLASS32, ELFDATA2LSB, EV_CURRENT */
    write_u8(header_buf, 0, 127);
    write_u8(header_buf, 1, 69);
    write_u8(header_buf, 2, 76);
    write_u8(header_buf, 3, 70);
    write_u8(header_buf, 4, 1);
    write_u8(header_buf, 5, 1);
    write_u8(header_buf, 6, 1);

    /* e_type (ET_EXEC = 2), e_machine (EM_386 = 0x03), e_version (1) */
    write_u16(header_buf, 16, 2);
    write_u16(header_buf, 18, 0x03);
    write_u32(header_buf, 20, 1);

    /* e_entry (24), e_phoff (28), e_shoff (32), e_flags (36) */
    write_u32(header_buf, 24, (unsigned int)(text_start_vaddr + (unsigned long)main_offset));
    write_u32(header_buf, 28, 52);

    /* e_ehsize (52), e_phentsize (32), e_phnum */
    write_u16(header_buf, 40, 52);
    write_u16(header_buf, 42, 32);
    write_u16(header_buf, 44, phnum);

    /* Phdr 0: code segment (PF_R | PF_X = 5) */
    write_u32(header_buf, 52, 1);
    write_u32(header_buf, 56, 0);
    write_u32(header_buf, 60, (unsigned int)base_vaddr);
    write_u32(header_buf, 64, (unsigned int)base_vaddr);
    write_u32(header_buf, 68, (unsigned int)text_end);
    write_u32(header_buf, 72, (unsigned int)text_end);
    write_u32(header_buf, 76, 5);
    write_u32(header_buf, 80, 4096);

    /* Phdr 1: page-aligned data segment (PF_R | PF_W = 6) */
    if (has_data) {
        write_u32(header_buf, 84, 1);
        write_u32(header_buf, 88, (unsigned int)code_padded);
        write_u32(header_buf, 92, (unsigned int)data_start_vaddr);
        write_u32(header_buf, 96, (unsigned int)data_start_vaddr);
        write_u32(header_buf, 100, (unsigned int)final_data_size);
        write_u32(header_buf, 104, (unsigned int)final_data_size);
        write_u32(header_buf, 108, 6);
        write_u32(header_buf, 112, 4096);
    }

    int out_fd = sys_open(output_path, 0x241, 0755);
    if (out_fd < 0) {
        print_str("Error: Could not open output file ");
        print_str(output_path);
        print_str("\n");
        return -1;
    }

    sys_write(out_fd, header_buf, headers_size);
    sys_write(out_fd, (char *)code_buf, final_code_size);
    if (has_data) {
        write_zero_padding(out_fd, code_padded - text_end);
        sys_write(out_fd, (char *)data_buf, final_data_size);
    }
    sys_close(out_fd);
    sys_chmod(output_path, 0755);

    return 0;
#else
    unsigned short phnum = has_data ? 2 : 1;
    unsigned long headers_size = 64 + (unsigned long)phnum * 56;
    unsigned long text_start_vaddr = base_vaddr + headers_size;
    unsigned long text_end = headers_size + final_code_size;
    unsigned long code_padded = (text_end + 4095UL) & ~4095UL;
    unsigned long data_start_vaddr = base_vaddr + code_padded;

    /* Patch global variables virtual addresses in code segment */
    int i = 0;
    while (i < val_patch_count) {
        int patch_address = val_patch_addresses[i];
        int offset = val_patch_offsets[i];
        unsigned long target_vaddr = data_start_vaddr + (unsigned long)offset;
        k_memcpy((char *)(code_buf + patch_address), (char *)&target_vaddr, 8);
        i = i + 1;
    }

    char header_buf[176];
    k_memset(header_buf, 0, sizeof(header_buf));

    /* e_ident: \x7FELF, ELFCLASS64, ELFDATA2LSB, EV_CURRENT */
    write_u8(header_buf, 0, 127);
    write_u8(header_buf, 1, 69);
    write_u8(header_buf, 2, 76);
    write_u8(header_buf, 3, 70);
    write_u8(header_buf, 4, 2);
    write_u8(header_buf, 5, 1);
    write_u8(header_buf, 6, 1);

    /* e_type (ET_EXEC = 2), e_machine (EM_X86_64 = 0x3E), e_version (1) */
    write_u16(header_buf, 16, 2);
    write_u16(header_buf, 18, 0x3E);
    write_u32(header_buf, 20, 1);

    /* e_entry (entry point address) */
    write_u64(header_buf, 24, text_start_vaddr + (unsigned long)main_offset);
    /* e_phoff (program header offset: 64) */
    write_u64(header_buf, 32, 64);

    /* e_ehsize (64), e_phentsize (56), e_phnum */
    write_u16(header_buf, 52, 64);
    write_u16(header_buf, 54, 56);
    write_u16(header_buf, 56, phnum);

    /* Phdr 0: code segment (PF_R | PF_X = 5) */
    write_u32(header_buf, 64, 1);
    write_u32(header_buf, 68, 5);
    write_u64(header_buf, 72, 0);
    write_u64(header_buf, 80, base_vaddr);
    write_u64(header_buf, 88, base_vaddr);
    write_u64(header_buf, 96, text_end);
    write_u64(header_buf, 104, text_end);
    write_u64(header_buf, 112, 4096);

    /* Phdr 1: page-aligned data segment (PF_R | PF_W = 6) */
    if (has_data) {
        write_u32(header_buf, 120, 1);
        write_u32(header_buf, 124, 6);
        write_u64(header_buf, 128, code_padded);
        write_u64(header_buf, 136, data_start_vaddr);
        write_u64(header_buf, 144, data_start_vaddr);
        write_u64(header_buf, 152, final_data_size);
        write_u64(header_buf, 160, final_data_size);
        write_u64(header_buf, 168, 4096);
    }

    int out_fd = sys_open(output_path, 0x241, 0755);
    if (out_fd < 0) {
        print_str("Error: Could not open output file ");
        print_str(output_path);
        print_str("\n");
        return -1;
    }

    sys_write(out_fd, header_buf, headers_size);
    sys_write(out_fd, (char *)code_buf, final_code_size);
    if (has_data) {
        write_zero_padding(out_fd, code_padded - text_end);
        sys_write(out_fd, (char *)data_buf, final_data_size);
    }
    sys_close(out_fd);
    sys_chmod(output_path, 0755);

    return 0;
#endif
}
