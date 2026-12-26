.. SPDX-License-Identifier: GPL-2.0-only

tee Freestanding Core Utility
=============================

The ``tee`` executable (``/bin/tee``) is a freestanding Ring 3 core utility that copies standard input to both standard output and one or more files.

1. Architectural Purpose
========================

Stream duplication is performed directly with POSIX file descriptors:

1. **Bounded Streaming**: Reads standard input in 4 KiB chunks and writes each chunk to standard output before replicating it to every opened destination.
2. **Multi-File Fan-Out**: Opens up to 32 destination files and continues writing healthy outputs when an individual destination fails.
3. **Pipeline Diagnostics**: Allows command pipelines to be observed on the console while simultaneously persisting traces to files for debugging.

2. Command-Line Options
=======================

.. list-table::
   :header-rows: 1
   :widths: 10 16 58

   * - Option
     - Long Option
     - Description
   * - ``-a``
     - ``--append``
     - Append to destination files instead of overwriting them
   * - ``-h``
     - ``--help``
     - Display usage summary and exit with status 0

3. Usage Examples
=================

.. code-block:: bash

   # Capture pipeline output while displaying it:
   keira:/# printf 'alpha\nbeta\n' | tee /tmp/log.txt
   alpha
   beta

   # Append additional pipeline output:
   keira:/# printf 'gamma\n' | tee -a /tmp/log.txt

   # Fan out to multiple files:
   keira:/# echo payload | tee /tmp/one.txt /tmp/two.txt

4. Technical Specifications
===========================

- **Source Path**: ``userland/coreutils/tee.c``
- **Binary Location**: ``/bin/tee``
- **System Calls**: ``SYS_OPEN``, ``SYS_READ``, ``SYS_WRITE`` and ``SYS_CLOSE``
- **Privilege Level**: Ring 3 unprivileged
