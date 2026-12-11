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

#include "codegen.h"
#include "common.h"
#include "lexer.h"
#include "parser.h"
#include "symbols.h"

#include <syscall.h>

/* Postfix Expressions: Array indexing, Post-Increment/Decrement */
void postfix_expr(void) {
    if (tok == TOK_IDENT) {
        char name[256];
        k_strcpy(name, token_string);
        match(TOK_IDENT);
        if (tok == TOK_INC || tok == TOK_DEC) {
            int is_dec = (tok == TOK_DEC);
            match(tok);
            int loc = lookup_local(name);
            if (loc != 0) {
                emit_inc_local(loc, 1, is_dec);
                return;
            }
            int glob = lookup_global(name);
            if (glob != -1) {
                emit_inc_global(glob, 1, is_dec);
                return;
            }
            error_msg("Undefined variable in postfix increment/decrement");
            sys_exit(1);
        } else if (tok == TOK_LPAREN) {
            match(TOK_LPAREN);
            if (k_strcmp(name, "syscall") == 0) {
                assignment_expr();
                emit_push_rax();
                match(TOK_COMMA);
                assignment_expr();
                emit_push_rax();
                match(TOK_COMMA);
                assignment_expr();
                emit_push_rax();
                match(TOK_COMMA);
                assignment_expr();
                emit_push_rax();
                match(TOK_RPAREN);
                emit_syscall_trampoline();
                return;
            }
            int arg_count = 0;
            if (tok != TOK_RPAREN) {
                assignment_expr();
                emit_push_rax();
                arg_count++;
                while (tok == TOK_COMMA) {
                    match(TOK_COMMA);
                    assignment_expr();
                    emit_push_rax();
                    arg_count++;
                }
            }
            match(TOK_RPAREN);
            emit_call(name, arg_count);
        } else {
            int loc = lookup_local(name);
            if (loc != 0) {
                emit_load_local(loc, 8);
            } else {
                int glob = lookup_global(name);
                if (glob == -1) {
                    error_msg("Undefined variable in postfix expression");
                    sys_exit(1);
                }
                if (is_global_array(name)) {
                    emit_addr_global(glob);
                } else {
                    emit_load_global(glob, 8);
                }
            }
        }
    } else {
        primary_expr();
    }

    while (tok == TOK_LBRACKET || tok == TOK_INC || tok == TOK_DEC) {
        if (tok == TOK_LBRACKET) {
            /* Array indexing: arr[index] */
            match(TOK_LBRACKET);
            emit_push_rax(); /* base address or pointer */
            expression();    /* index */
            match(TOK_RBRACKET);

            /* index in rax, base in top-of-stack */
            emit_pop_rcx(); /* rcx = base */
            emit_add();     /* rax = base + index (dual-arch safe) */
            emit_deref(1);  /* byte deref */
        } else if (tok == TOK_INC) {
            match(TOK_INC);
            /* Post-increment fallback on non-lvalue */
            emit_push_rax();
            emit_load_imm(1);
            emit_pop_rcx();
            emit_add();
        } else if (tok == TOK_DEC) {
            match(TOK_DEC);
            emit_push_rax();
            emit_load_imm(1);
            emit_pop_rcx();
            emit_sub();
        }
    }
}
