.. SPDX-License-Identifier: GPL-2.0-only

Virtual Terminals & Line Discipline Architecture
================================================

Subsystem Overview
------------------

The virtual terminal and TTY line discipline in ``crates/io/src/tty/`` provides POSIX-compliant terminal emulation, connecting character input devices (serial COM1 and PS/2 keyboards) to userland shells and utilities.

Line Discipline Modes
---------------------

1. **Canonical Mode (``ICANON``)**: Input characters are buffered internally until a newline (``\n``) or carriage return (``\r``) is received, enabling line editing, backspace handling (``\b``) and word erasure before returning data to ``sys_read``.
2. **Raw Mode**: Characters are returned immediately without line buffering or escape interpretation, suitable for interactive applications, text editors and curses-based interfaces.
3. **Echo Control (``ECHO``)**: Automatically reflects typed characters to the active video display and serial UART output.

Signal Generation
-----------------

When the ``ISIG`` attribute flag is set, special keyboard control characters generate asynchronous POSIX signals delivered directly to the foreground process group:

* **Ctrl+C (ASCII ``0x03``)**: Dispatches ``SIGINT`` (Signal 2) to terminate execution.
* **Ctrl+\\ (ASCII ``0x1C``)**: Dispatches ``SIGQUIT`` (Signal 3) with core dump.
* **Ctrl+Z (ASCII ``0x1A``)**: Dispatches ``SIGTSTP`` (Signal 20) to suspend foreground processes for shell job control.
