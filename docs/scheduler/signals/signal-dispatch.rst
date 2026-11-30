.. SPDX-License-Identifier: GPL-2.0-only

Signal Delivery Frames & sigreturn Trampoline
=============================================

Signal Delivery Mechanics
-------------------------

When the scheduler determines that a userland task has pending asynchronous signals upon returning from an interrupt or system call, it constructs an architectural execution frame in user space rather than executing the signal in supervisor mode:

1. **Stack Frame Setup**: Allocates a ``SigContext`` structure directly onto the user stack (``user_rsp``), preserving active general-purpose registers (``RAX``, ``RBX``, ``RCX``, ``RDX``, ``RSI``, ``RDI``, ``RBP``, ``R8`` through ``R15``) and CPU flags (``RFLAGS``).
2. **Trampoline Injection**: Injects a return address pointing to the userland signal restorer or system call trampoline executing ``sys_sigreturn`` (Syscall 15).
3. **Control Transfer**: Updates the task instruction pointer (``RIP`` / ``EIP``) to point to the registered user signal handler and sets the first argument register (``RDI`` on ``x86_64``) to the signal number.

Context Restoration (sigreturn)
-------------------------------

When the userland signal handler finishes execution, it returns to the trampoline address, triggering ``sys_sigreturn``:

* **Kernel Verification**: The kernel reads the ``SigContext`` frame from the user stack, validating register bounds and canonical address ranges.
* **State Restoration**: Restores original execution registers, CPU flags and stack pointers without side effects.
* **Resumed Execution**: Execution continues from the exact instruction interrupted by the signal or hardware exception.
