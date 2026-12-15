.. SPDX-License-Identifier: GPL-2.0-only

User Pointer Validation & Safe Copy Primitives
==============================================

Security Architecture & Memory Boundary
---------------------------------------

To protect kernel memory from malicious or malformed user-space pointers, all system call handlers validate user memory arguments using helper routines in ``crates/syscall/src/user_copy/`` (``validate.rs``, ``buffer.rs`` and ``string.rs``).

Validation Rules
----------------

The function ``validate_user_ptr(ptr: u64, len: u64, require_writable: bool) -> Result<(), i64>`` enforces strict memory boundaries before data transfer begins:

1. **Null & Low Memory Guard**: Rejects pointers below ``0x10000`` (64 KiB zero-page guard) to trap null pointer dereferences and small offsets.
2. **Canonical User Space Boundary**:

   * On ``x86_64``, the memory span ``[ptr, ptr + len)`` must reside strictly within lower-half canonical user space (at or below ``0x0000_7FFF_FFFF_FFFF``). Pointers crossing into kernel or non-canonical addresses are rejected immediately with ``-EFAULT``.
   * On ``i686``, the range must reside strictly at or below ``0xBFFF_FFFF`` (below ``0xC000_0000``).

3. **Arithmetic Overflow Guard**: Start and length additions use checked arithmetic (``checked_add``), rejecting integer wrap-around attacks.

Safe Copy Primitives
--------------------

* ``copy_from_user(dest: &mut [u8], src: u64) -> Result<(), i64>``: Validates the source pointer and copies data from user space into a kernel buffer.
* ``copy_to_user(dest: u64, src: &[u8]) -> Result<(), i64>``: Validates the destination pointer and copies kernel data out to user space.
* ``read_user_string(ptr: u64, buf: &mut [u8]) -> Result<usize, i64>``: Safely copies null-terminated ASCII strings (such as file paths and environment variables), enforcing maximum buffer length limits.
