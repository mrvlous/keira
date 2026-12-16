.. SPDX-License-Identifier: GPL-2.0-only

POSIX System Call Error Numbers & Mapping
=========================================

Error Model Architecture
------------------------

System calls in Keira return standardized POSIX error codes defined in ``crates/syscall/src/user_copy/errno.rs``. On ``x86_64`` and ``i686``, successful system calls return non-negative integer values (:math:`\ge 0`), while failed system calls return negated error numbers (``-errno``).

Standard Error Definitions
--------------------------

.. list-table::
   :header-rows: 1
   :widths: 15 15 70

   * - Error Constant
     - Numeric ID
     - Description & Kernel Semantics
   * - ``EPERM``
     - 1
     - Operation not permitted; non-root caller attempted privileged action.
   * - ``ENOENT``
     - 2
     - No such file or directory; path resolution failed.
   * - ``ESRCH``
     - 3
     - No such process; target PID does not exist in task registry.
   * - ``EIO``
     - 5
     - Hardware I/O error during storage or controller communication.
   * - ``EBADF``
     - 9
     - Bad file descriptor; descriptor index out of range or not open.
   * - ``EAGAIN``
     - 11
     - Resource temporarily unavailable; try operation again later.
   * - ``ENOMEM``
     - 12
     - Out of memory; buddy allocator or slab cache allocation failed.
   * - ``EACCES``
     - 13
     - Permission denied; file mode permissions prevent read/write.
   * - ``EFAULT``
     - 14
     - Bad address; pointer points to unmapped or kernel memory.
   * - ``EBUSY``
     - 16
     - Device or resource busy; active advisory write lock held.
   * - ``EEXIST``
     - 17
     - File exists; cannot overwrite without truncation flag.
   * - ``ENODEV``
     - 19
     - No such device; referenced device node not registered.
   * - ``ENOTDIR``
     - 20
     - Not a directory; component in path prefix is regular file.
   * - ``EISDIR``
     - 21
     - Is a directory; regular file operation attempted on directory.
   * - ``EINVAL``
     - 22
     - Invalid argument; out-of-range flag or configuration parameter.
   * - ``EMFILE``
     - 24
     - Too many open files; task descriptor table exhausted (``MAX_FDS = 32``).
   * - ``ENOSPC``
     - 28
     - No space left on device; filesystem or disk capacity full.
   * - ``EPIPE``
     - 32
     - Broken pipe; write to pipe or socket with no readers.
