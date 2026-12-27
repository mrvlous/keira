.. SPDX-License-Identifier: GPL-2.0-only

Control Groups (cgroups) Hierarchy & Namespace Isolation
========================================================

Hierarchical Namespace Structure
--------------------------------

The cgroups subsystem in ``crates/task/src/cgroups/`` (``model.rs`` and ``namespace.rs``) organizes resource accounting into a static table ``CGROUP_TABLE`` of up to ``MAX_CGROUPS = 8`` ``Cgroup`` entries:

* **Root Group (``root``, ID 0)**: Default global group with 64 MiB memory ceiling and 1024 CPU shares.
* **System Slice (``system.slice``, ID 1)**: Houses background kernel tasks with 16 MiB memory limit and 512 CPU shares.
* **User Slice (``user.slice``, ID 2)**: Encompasses Ring 3 userland workloads with 32 MiB memory limit and 512 CPU shares.

Subsystem Controllers
---------------------

1. **CPU Shares (``max_cpu_shares`` / ``cpu_ticks`` / ``cpu_credit``)**: Tracks relative CPU weights per control group, accumulates weighted credit from scheduler ticks (``refill_cgroup_credits``) and charges runnable share weight when scheduled (``charge_cgroup_cpu_tick``). Groups configured with zero shares are gated out permanently while positive-share groups with exhausted credit are skipped until refilled.
2. **Memory Accounting (``max_memory_bytes`` / ``used_memory_bytes``)**: Charges live ``mmap``, ``brk`` and stack allocations against per-group ceilings through ``charge_current_task_memory()`` and releases them on unmap, shrink or task reap.
3. **Task Membership (``task_count``)**: Tracks each task's ``cgroup_id`` across spawn, fork and clone and decrements the count when the task is reaped.
4. **PID Namespace Translation**: ``translate_pid_to_namespace()`` in ``crates/task/src/cgroups/namespace.rs`` maps host PIDs into isolated namespace IDs (``host_pid + ns_id * 1000``).
