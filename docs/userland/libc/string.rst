.. SPDX-License-Identifier: GPL-2.0-only

POSIX String & Memory Operations (string)
=========================================

Memory & String Architecture
----------------------------

The string library in ``userland/libc/src/string/`` provides optimized byte block manipulation and null-terminated string inspection routines (``userland/libc/include/string.h``):

Raw Memory Manipulation
-----------------------

* ``memcpy(dst, src, n)``: Copies ``n`` bytes from source to destination buffer, optimized using architecture-native word and register transfers.
* ``memmove(dst, src, n)``: Copies ``n`` bytes between memory regions that may overlap, dynamically adjusting copying direction to prevent corruption.
* ``memset(dst, c, n)``: Fills the first ``n`` bytes of memory with the specified byte value.
* ``memcmp(s1, s2, n)``: Compares the first ``n`` bytes of two memory areas lexicographically.
* ``memchr(s, c, n)``: Scans the first ``n`` bytes of memory for the first occurrence of character ``c``.

Null-Terminated String Primitives
---------------------------------

* ``strlen(s)``: Computes the length of a null-terminated byte string excluding the terminating null character.
* ``strcpy(dst, src)`` / ``strncpy(dst, src, n)``: Copies string data into destination buffers with bounded length safeguards.
* ``strcat(dst, src)`` / ``strncat(dst, src, n)``: Appends source strings onto existing null-terminated destination strings.
* ``strcmp(s1, s2)`` / ``strncmp(s1, s2, n)``: Performs lexicographical comparisons between strings.
* ``strchr(s, c)`` / ``strrchr(s, c)``: Locates the first or last occurrence of a character within a string.
* ``strstr(haystack, needle)``: Locates the first occurrence of a substring within another string.
* ``strtok(str, delim)``: Breaks a string into tokens based on specified delimiter characters.
