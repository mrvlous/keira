.. SPDX-License-Identifier: GPL-2.0-only

POSIX Time & Monotonic Clocks
=============================

Timekeeping Subsystem
---------------------

The time library in ``userland/libc/src/time/`` provides standard time measurement, sleeping and calendar conversion:

Standard API Functions
----------------------

* ``time(tloc)``: Returns the current epoch timestamp in seconds since January 1, 1970 UTC via ``sys_time`` (Syscall 13).
* ``gettimeofday(tv, tz)``: Obtains microsecond-precision time via ``sys_gettimeofday`` (Syscall 96).
* ``nanosleep(req, rem)``: Suspends execution for high-resolution intervals via ``sys_nanosleep`` (Syscall 35), utilizing the kernel HPET timer.
* ``clock_gettime(clk_id, tp)``: Queries ``CLOCK_REALTIME`` (wall-clock time) or ``CLOCK_MONOTONIC`` (unadjusted uptime ticks).
