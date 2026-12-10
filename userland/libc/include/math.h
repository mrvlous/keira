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

#ifndef _KEIRA_MATH_H
#define _KEIRA_MATH_H

int isqrt(int x);
int ipow(int base, int exp);
int min(int a, int b);
int max(int a, int b);
int clamp(int val, int min_val, int max_val);
int abs(int x);
long labs(long x);
int gcd(int a, int b);
int lcm(int a, int b);

/* Fixed-point scientific trigonometry (scaled by 10000) */
int sin_fp(int deg);
int cos_fp(int deg);
int atan2_fp(int y, int x);
int hypot_fp(int x, int y);

#endif /* _KEIRA_MATH_H */
