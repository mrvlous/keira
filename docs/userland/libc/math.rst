.. SPDX-License-Identifier: GPL-2.0-only

Freestanding Mathematical Functions (libm)
==========================================

Mathematical Operations
-----------------------

The freestanding math routines in ``userland/libc/src/math/`` provide foundational numeric calculation support without linking external math libraries:

Supported Functions
-------------------

* ``abs(j)`` / ``labs(j)``: Computes the absolute value of integer parameters.
* Floating-point emulation and integer power functions.
* Division and modulo routines with zero-divisor validation preventing ``#DE`` CPU traps.
