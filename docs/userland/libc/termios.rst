.. SPDX-License-Identifier: GPL-2.0-only

POSIX Terminal Interface (termios)
==================================

Terminal Configuration Subsystem
--------------------------------

The termios interface in ``userland/libc/src/termios/`` controls terminal communication attributes and line disciplines:

Functions & Control Operations
------------------------------

* ``tcgetattr(fd, termios_p)``: Queries active terminal attributes from the kernel via ``sys_ioctl`` with ``TCGETS`` (``0x5401``).
* ``tcsetattr(fd, optional_actions, termios_p)``: Modifies terminal attributes (``TCSANOW``, ``TCSADRAIN``, ``TCSAFLUSH``) via ``sys_ioctl`` with ``TCSETS`` (``0x5402``), configuring canonical input (``ICANON``), local echo (``ECHO``) and signal generation (``ISIG``).
* ``struct termios`` fields ``c_ispeed`` and ``c_ospeed`` store input and output baud rate values.
