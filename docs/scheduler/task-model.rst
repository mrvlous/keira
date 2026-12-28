.. SPDX-License-Identifier: GPL-2.0-only

Process Control Block (PCB) & Task Model Architecture
======================================================

Task Representation (Task Structure)
------------------------------------

Every execution context in Keira (both kernel background threads and Ring 3 userland processes) is represented by a ``Task`` structure defined in ``crates/task/src/types/task.rs``:

Core PCB Fields
~~~~~~~~~~~~~~~

.. list-table::
   :header-rows: 1
   :widths: 20 25 55

   * - Field
     - Type
     - Description & Role
   * - ``id``
     - ``usize``
     - Unique task/process identifier allocated from atomic PID counter.
   * - ``parent_id``
     - ``usize``
     - Parent process identifier for hierarchical process trees.
   * - ``state``
     - ``TaskState``
     - Current state (``Created``, ``Ready``, ``Running``, ``Blocked``, ``Exited(i32)`` or ``Zombie(i32)``).
   * - ``on_cpu``
     - ``bool``
     - Tracks whether task is actively executing on a CPU core, preventing exit UAF.
   * - ``rsp``
     - ``u64``
     - Saved kernel stack pointer during context switches.
   * - ``pml4_phys``
     - ``u64``
     - Physical address of the root page table (PML4 on ``x86_64``; unused flat-mode placeholder on ``i686``).
   * - ``tls``
     - ``u64``
     - Thread Local Storage base address restored to ``IA32_FS_BASE`` MSR (``0xC000_0100``).
   * - ``mem_slot`` / ``mem_owner``
     - ``u8`` / ``bool``
     - Flat-memory process image snapshot slot on ``i686`` and whether this task owns (releases) the slot.
   * - ``fds``
     - ``[FileDescriptor; MAX_FDS]``
     - Per-process file descriptor table (``MAX_FDS = 32``; sockets, pipes, files and devices).
   * - ``uid`` / ``euid``
     - ``u32``
     - Real and effective User IDs for POSIX DAC permission enforcement.
   * - ``gid`` / ``egid``
     - ``u32``
     - Real and effective Group IDs for access control.
   * - ``pgid`` / ``sid``
     - ``usize``
     - Process group ID and session ID for POSIX job control.
   * - ``seccomp``
     - ``SeccompState``
     - Per-task seccomp sandbox mode, mask and syscall telemetry copied across fork/clone.
   * - ``cgroup_id`` / ``cgroup_charged_bytes``
     - ``u32`` / ``u64``
     - Owning control-group identifier and charged memory accounting for quota enforcement.
   * - ``cwd``
     - ``[u8; 128]``
     - Absolute canonical current working directory path.
