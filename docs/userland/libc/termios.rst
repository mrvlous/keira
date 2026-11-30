.. SPDX-License-Identifier: GPL-2.0-only

POSIX Terminal Interface (termios)
==================================

Terminal Configuration Subsystem
--------------------------------

The termios interface in ``userland/libc/src/termios/`` controls terminal communication attributes, baud rates and line disciplines:

Functions & Control Operations
------------------------------

* ``tcgetattr(fd, termios_p)``: Queries active terminal attributes from the kernel via ``sys_ioctl`` with ``TCGETS`` (``0x5401``).
* ``tcsetattr(fd, optional_actions, termios_p)``: Modifies terminal attributes via ``sys_ioctl`` with ``TCSETS`` (``0x5402``), configuring canonical input (``ICANON``), local echo (``ECHO``) and signal generation (``ISIG``).
* ``cfsetispeed()`` / ``cfsetospeed()``: Sets standard serial transmission rates (such as ``B115200``).
