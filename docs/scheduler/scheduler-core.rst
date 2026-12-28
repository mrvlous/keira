.. SPDX-License-Identifier: GPL-2.0-only

Preemptive Task Scheduler Architecture
======================================

Keira features a preemptive multitasking engine with round-robin time slicing and priority class scheduling.

1. Task Lifecycle & State Machine
=================================

.. code-block:: text

   stateDiagram-v2
       [*] --> Ready: spawn_user() / fork_current()
       Ready --> Running: pick_next_task()
       Running --> Ready: APIC Timer Preemption (schedule_tick())
       Running --> Blocked: sys_waitpid() / sys_futex() / sleep
       Blocked --> Ready: Event Signaled / Data Available
       Running --> Zombie: exit_current() (SYS_EXIT)
       Zombie --> [*]: Parent Reaps (sys_waitpid())

2. Task Control Block (TCB / Task)
==================================

Every thread or process is tracked by ``Task`` in ``crates/task/src/types/task.rs``:

.. code-block:: rust

   pub struct Task {
       pub id: usize,
       pub name: &'static str,
       pub comm: [u8; 32],
       pub comm_len: usize,
       pub cmdline: [u8; 128],
       pub cmdline_len: usize,
       pub rsp: u64,
       pub stack_addr: u64,
       pub state: TaskState,
       pub fds: [FileDescriptor; MAX_FDS],
       pub program_break: u64,
       pub program_break_start: u64,
       pub cwd: [u8; 128],
       pub cwd_len: usize,
       pub parent_id: usize,
       pub pml4_phys: u64,
       pub exit_code: i32,
       pub is_user: bool,
       pub uid: u32,
       pub gid: u32,
       pub euid: u32,
       pub egid: u32,
       pub saved_sigcontext: Option<InterruptContext>,
       pub signal_mask: u32,
       pub pending_signals: u32,
       pub is_orphan: bool,
       pub tgid: usize,
       pub is_thread: bool,
       pub clear_child_tid: u64,
       pub tls: u64,
       pub cpu_ticks: u64,
       pub switches: u64,
       pub stack_aslr_offset: u64,
       pub mmap_aslr_offset: u64,
       pub brk_aslr_offset: u64,
       pub rlimits: [crate::rlimit::RLimit; crate::rlimit::RLIM_NLIMITS],
       pub seccomp: crate::security::seccomp::SeccompState,
       pub pgid: usize,
       pub sid: usize,
       pub on_cpu: bool,
       pub cgroup_id: u32,
       pub cgroup_charged_bytes: u64,
       pub mem_slot: u8,
       pub mem_owner: bool,
   }

3. Preemption & Context Switch (schedule_tick)
==============================================

When the Local APIC timer fires an interrupt:

1. The CPU pushes ``%cs``, ``%rip``, ``%rflags``, ``%ss`` and ``%rsp`` onto the current task's kernel stack.
2. The ISR saves general-purpose registers and invokes ``schedule_tick(current_rsp)`` in ``crates/task/src/scheduler/dispatch.rs``.
3. ``pick_next_task()`` in ``crates/task/src/scheduler/work_stealing.rs`` selects the next ``Ready`` task from the local runqueue or steals from another core.
4. If switching address spaces, ``CR3`` is reloaded with the target task's ``pml4_phys`` page table root on ``x86_64``. On ``i686`` the scheduler calls ``switch_user_memory()`` to snapshot the outgoing flat-memory image and restore the incoming task's image slot.
5. The TSS ``RSP0`` pointer is updated via ``set_kernel_stack()`` to the target task's kernel stack top (``TASK_STACK_PAGES = 8`` for 32 KiB on ``x86_64``, ``TASK_STACK_PAGES = 4`` for 16 KiB on ``i686``).
6. The ISR restores registers from the returned stack pointer and executes ``iretq`` to resume the new task.
