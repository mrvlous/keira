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

#include <stdio.h>
#include <syscall.h>

int vsnprintf(char *str, size_t size, const char *format, va_list ap) {
    if (!format || size == 0)
        return 0;

    size_t idx = 0;
    while (*format && idx + 1 < size) {
        if (*format != '%') {
            str[idx++] = *format++;
            continue;
        }

        format++;
        if (*format == '\0')
            break;
        if (*format == '%') {
            str[idx++] = '%';
            format++;
            continue;
        }

        int left_align = 0;
        int zero_pad = 0;
        while (*format == '-' || *format == '0') {
            if (*format == '-')
                left_align = 1;
            else if (*format == '0')
                zero_pad = 1;
            format++;
        }

        int width = 0;
        while (*format >= '0' && *format <= '9') {
            width = width * 10 + (*format - '0');
            format++;
        }

        int is_long = 0;
        int is_long_long = 0;
        while (*format == 'l' || *format == 'z' || *format == 'h') {
            if (*format == 'l') {
                if (is_long)
                    is_long_long = 1;
                else
                    is_long = 1;
            } else if (*format == 'z') {
                is_long = 1;
            }
            format++;
        }

        if (*format == 's') {
            const char *s = va_arg(ap, const char *);
            if (!s)
                s = "(null)";
            size_t slen = 0;
            const char *tmp = s;
            while (*tmp++)
                slen++;

            if (!left_align && width > (int)slen) {
                for (int p = 0; p < width - (int)slen && idx + 1 < size; p++) {
                    str[idx++] = ' ';
                }
            }
            while (*s && idx + 1 < size) {
                str[idx++] = *s++;
            }
            if (left_align && width > (int)slen) {
                for (int p = 0; p < width - (int)slen && idx + 1 < size; p++) {
                    str[idx++] = ' ';
                }
            }
            format++;
        } else if (*format == 'd' || *format == 'i') {
            long long val = is_long_long ? va_arg(ap, long long)
                            : is_long    ? (long long)va_arg(ap, long)
                                         : (long long)va_arg(ap, int);
            char num_buf[32];
            int nidx = 0;
            int neg = 0;
            if (val == 0) {
                num_buf[nidx++] = '0';
            } else {
                unsigned long long uval;
                if (val < 0) {
                    neg = 1;
                    uval = (unsigned long long)(-(val + 1)) + 1ULL;
                } else {
                    uval = (unsigned long long)val;
                }
                while (uval > 0 && nidx < 30) {
                    num_buf[nidx++] = '0' + (int)(uval % 10);
                    uval /= 10;
                }
            }
            int total_len = nidx + (neg ? 1 : 0);
            int pad_len = (width > total_len) ? (width - total_len) : 0;
            if (!left_align && !zero_pad && pad_len > 0) {
                for (int p = 0; p < pad_len && idx + 1 < size; p++) {
                    str[idx++] = ' ';
                }
            }
            if (neg && idx + 1 < size) {
                str[idx++] = '-';
            }
            if (!left_align && zero_pad && pad_len > 0) {
                for (int p = 0; p < pad_len && idx + 1 < size; p++) {
                    str[idx++] = '0';
                }
            }
            while (nidx > 0 && idx + 1 < size) {
                str[idx++] = num_buf[--nidx];
            }
            if (left_align && pad_len > 0) {
                for (int p = 0; p < pad_len && idx + 1 < size; p++) {
                    str[idx++] = ' ';
                }
            }
            format++;
        } else if (*format == 'u') {
            unsigned long long val = is_long_long ? va_arg(ap, unsigned long long)
                                     : is_long    ? (unsigned long long)va_arg(ap, unsigned long)
                                                  : (unsigned long long)va_arg(ap, unsigned int);
            char num_buf[32];
            int nidx = 0;
            if (val == 0) {
                num_buf[nidx++] = '0';
            } else {
                while (val > 0 && nidx < 30) {
                    num_buf[nidx++] = '0' + (val % 10);
                    val /= 10;
                }
            }
            int pad_len = (width > nidx) ? (width - nidx) : 0;
            if (!left_align && pad_len > 0) {
                char pad_ch = zero_pad ? '0' : ' ';
                for (int p = 0; p < pad_len && idx + 1 < size; p++) {
                    str[idx++] = pad_ch;
                }
            }
            while (nidx > 0 && idx + 1 < size) {
                str[idx++] = num_buf[--nidx];
            }
            if (left_align && pad_len > 0) {
                for (int p = 0; p < pad_len && idx + 1 < size; p++) {
                    str[idx++] = ' ';
                }
            }
            format++;
        } else if (*format == 'o') {
            unsigned long long val = is_long_long ? va_arg(ap, unsigned long long)
                                     : is_long    ? (unsigned long long)va_arg(ap, unsigned long)
                                                  : (unsigned long long)va_arg(ap, unsigned int);
            char num_buf[32];
            int nidx = 0;
            if (val == 0) {
                num_buf[nidx++] = '0';
            } else {
                while (val > 0 && nidx < 30) {
                    num_buf[nidx++] = '0' + (int)(val & 7);
                    val >>= 3;
                }
            }
            int pad_len = (width > nidx) ? (width - nidx) : 0;
            if (!left_align && pad_len > 0) {
                char pad_ch = zero_pad ? '0' : ' ';
                for (int p = 0; p < pad_len && idx + 1 < size; p++) {
                    str[idx++] = pad_ch;
                }
            }
            while (nidx > 0 && idx + 1 < size) {
                str[idx++] = num_buf[--nidx];
            }
            if (left_align && pad_len > 0) {
                for (int p = 0; p < pad_len && idx + 1 < size; p++) {
                    str[idx++] = ' ';
                }
            }
            format++;
        } else if (*format == 'x' || *format == 'X' || *format == 'p') {
            int upper = (*format == 'X');
            unsigned long long val = is_long_long ? va_arg(ap, unsigned long long)
                                     : is_long    ? (unsigned long long)va_arg(ap, unsigned long)
                                     : (*format == 'p')
                                         ? (unsigned long long)(uintptr_t)va_arg(ap, void *)
                                         : (unsigned long long)va_arg(ap, unsigned int);
            char num_buf[32];
            int nidx = 0;
            if (val == 0) {
                num_buf[nidx++] = '0';
            } else {
                while (val > 0 && nidx < 30) {
                    int d = val & 0xF;
                    num_buf[nidx++] = (d < 10) ? ('0' + d) : ((upper ? 'A' : 'a') + d - 10);
                    val >>= 4;
                }
            }
            int pad_len = (width > nidx) ? (width - nidx) : 0;
            if (!left_align && pad_len > 0) {
                char pad_ch = zero_pad ? '0' : ' ';
                for (int p = 0; p < pad_len && idx + 1 < size; p++) {
                    str[idx++] = pad_ch;
                }
            }
            while (nidx > 0 && idx + 1 < size) {
                str[idx++] = num_buf[--nidx];
            }
            if (left_align && pad_len > 0) {
                for (int p = 0; p < pad_len && idx + 1 < size; p++) {
                    str[idx++] = ' ';
                }
            }
            format++;
        } else if (*format == 'c') {
            char c = (char)va_arg(ap, int);
            str[idx++] = c;
            format++;
        } else if (*format != '\0') {
            str[idx++] = *format++;
        }
    }
    str[idx] = '\0';
    return (int)idx;
}

int snprintf(char *str, size_t size, const char *format, ...) {
    va_list ap;
    va_start(ap, format);
    int ret = vsnprintf(str, size, format, ap);
    va_end(ap);
    return ret;
}

int vsprintf(char *str, const char *format, va_list ap) {
    return vsnprintf(str, 65536, format, ap);
}

int sprintf(char *str, const char *format, ...) {
    va_list ap;
    va_start(ap, format);
    int ret = vsnprintf(str, 65536, format, ap);
    va_end(ap);
    return ret;
}

int vprintf(const char *format, va_list ap) {
    char buf[1024];
    int len = vsnprintf(buf, sizeof(buf), format, ap);
    if (len > 0)
        sys_write(1, buf, (size_t)len);
    return len;
}

int printf(const char *format, ...) {
    va_list ap;
    va_start(ap, format);
    int ret = vprintf(format, ap);
    va_end(ap);
    return ret;
}

int vfprintf(FILE *stream, const char *format, va_list ap) {
    if (!stream)
        return -1;
    char buf[1024];
    int len = vsnprintf(buf, sizeof(buf), format, ap);
    if (len > 0) {
        size_t written = fwrite(buf, 1, (size_t)len, stream);
        return (int)written;
    }
    return len;
}

int fprintf(FILE *stream, const char *format, ...) {
    va_list ap;
    va_start(ap, format);
    int ret = vfprintf(stream, format, ap);
    va_end(ap);
    return ret;
}
