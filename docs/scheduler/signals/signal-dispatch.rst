.. SPDX-License-Identifier: GPL-2.0-only

Signal Delivery Frames & sigreturn Trampoline
=============================================

Signal Delivery Mechanics
-------------------------

When the scheduler determines that a userland task has pending asynchronous signals upon returning from an interrupt or system call, it preserves the interrupted register state in ``saved_sigcontext`` (``Option<InterruptContext>``) and transfers execution to the registered userland handler:

1. **Context Preservation**: Stores the interrupted ``InterruptContext`` via ``set_saved_sigcontext()`` in ``crates/task/src/scheduler/signal.rs``, preserving general-purpose registers and CPU flags.
2. **Trampoline Injection**: Sets up the userland signal restorer or trampoline executing ``SYS_SIGRETURN`` (Syscall 65 in ``crates/syscall/src/table/numbers/signal.rs``).
3. **Control Transfer**: Updates the task instruction pointer (``RIP`` / ``EIP``) to point to the registered user signal handler (``SYS_SIGACTION``, Syscall 64) and passes the signal number as the first argument.

Context Restoration (sigreturn)
-------------------------------

When the userland signal handler finishes execution, it returns to the trampoline address, triggering ``SYS_SIGRETURN`` (Syscall 65):

* **Kernel Verification**: The kernel retrieves the saved ``InterruptContext`` via ``take_saved_sigcontext()``, validating register bounds and canonical address ranges.
* **State Restoration**: Restores original execution registers, CPU flags and stack pointers without side effects.
* **Resumed Execution**: Execution continues from the exact instruction interrupted by the signal or hardware exception.
