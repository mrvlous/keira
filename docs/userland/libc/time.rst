.. SPDX-License-Identifier: GPL-2.0-only

POSIX Time & Monotonic Clocks
=============================

Timekeeping Subsystem
---------------------

The time library in ``userland/libc/src/time/`` provides standard time measurement, sleeping and calendar conversion:

Standard API Functions
----------------------

* ``time(tloc)``: Returns the current system uptime timestamp in seconds via ``sys_uptime`` (Syscall 4).
* ``gettimeofday(tv, tz)``: Obtains microsecond-precision time via ``SYS_GETTIMEOFDAY`` (Syscall 53).
* ``nanosleep(req, rem)``: Suspends execution for high-resolution intervals via ``SYS_NANOSLEEP`` (Syscall 67), utilizing the kernel HPET timer.
* ``clock_gettime(clk_id, tp)``: Queries ``CLOCK_REALTIME`` (wall-clock time) or ``CLOCK_MONOTONIC`` (unadjusted uptime ticks) via ``SYS_CLOCK_GETTIME`` (Syscall 66).
