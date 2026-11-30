.. SPDX-License-Identifier: GPL-2.0-only

Dual-Architecture System Call Calling Conventions
=================================================

Architectural Registers & ABI Specifications
--------------------------------------------

Keira implements Linux-compatible system call conventions across modern 64-bit Long Mode (``x86_64``) and 32-bit Protected Mode (``i686``) hardware architectures:

x86_64 Fast System Call ABI (syscall)
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

On ``x86_64``, userland applications transition to Ring 0 supervisor mode using the dedicated ``syscall`` instruction:

.. list-table::
   :header-rows: 1
   :widths: 20 25 55

   * - Register
     - Semantic Role
     - Notes & Preservation Rules
   * - ``RAX``
     - System call vector ID
     - Holds 64-bit return value or negated error code (``-errno``).
   * - ``RDI``
     - Argument 1
     - Unsigned 64-bit integer, file descriptor or virtual pointer.
   * - ``RSI``
     - Argument 2
     - Unsigned 64-bit integer or virtual buffer pointer.
   * - ``RDX``
     - Argument 3
     - Unsigned 64-bit length, flags or mode mask.
   * - ``R10``
     - Argument 4
     - Passed in ``R10`` (replaces ``RCX`` which hardware overwrites with ``RIP``).
   * - ``R8``
     - Argument 5
     - Additional parameter.
   * - ``R9``
     - Argument 6
     - Additional parameter.
   * - ``RCX``, ``R11``
     - Clobbered by hardware
     - Hardware saves user ``RIP`` in ``RCX`` and user ``RFLAGS`` in ``R11``.

i686 Software Interrupt ABI (int 0x80)
~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~

On ``i686``, userland applications transition to supervisor mode via software interrupt vector ``0x80``:

* **Syscall Vector**: Passed in ``EAX``. Returns result or negated error in ``EAX``.
* **Arguments 1-6**: Passed sequentially in ``EBX``, ``ECX``, ``EDX``, ``ESI``, ``EDI`` and ``EBP``.
