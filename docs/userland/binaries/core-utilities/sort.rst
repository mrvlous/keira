.. SPDX-License-Identifier: GPL-2.0-only

sort Freestanding Core Utility
==============================

The ``sort`` executable (``/bin/sort``) is a freestanding Ring 3 core utility that sorts text lines from files or standard input.

1. Architectural Purpose
========================

Line sorting is implemented entirely in userspace using standard POSIX file descriptor and memory allocation interfaces:

1. **Streaming Input**: Reads input files or standard input in 4 KiB chunks into a growable heap buffer using bounded ``read`` calls.
2. **In-Memory Line Sorting**: Splits newline-delimited records into an array of line pointers and sorts them with the libc ``qsort`` implementation using lexicographic or numeric comparison.
3. **Pipeline Integration**: Writes sorted output to standard output or an explicit ``-o`` file with support for reverse ordering and duplicate suppression.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 10 16 58

   * - Option
     - Long Option
     - Description
   * - ``-n``
     - ``--numeric-sort``
     - Compare lines according to leading signed integer value
   * - ``-r``
     - ``--reverse``
     - Reverse the result of comparisons
   * - ``-u``
     - ``--unique``
     - Output only the first line from each set of equal lines
   * - ``-o FILE``
     - ``--output=FILE``
     - Write the sorted result to FILE instead of standard output
   * - ``-h``
     - ``--help``
     - Display usage summary and exit with status 0

3. Usage Examples
=================

.. code-block:: bash

   # Sort lines lexicographically:
   keira:/# printf 'delta\nalpha\ngamma\n' | sort
   alpha
   delta
   gamma

   # Sort numbers in reverse order:
   keira:/# printf '10\n2\n33\n' | sort -nr
   33
   10
   2

   # Remove duplicate lines and save result:
   keira:/# printf 'b\na\nb\n' | sort -u -o /tmp/sorted.txt

4. Technical Specifications
===========================

- **Source Path**: ``userland/coreutils/sort.c``
- **Binary Location**: ``/bin/sort``
- **System Calls**: ``SYS_OPEN``, ``SYS_READ``, ``SYS_WRITE`` and ``SYS_CLOSE``
- **Privilege Level**: Ring 3 unprivileged
