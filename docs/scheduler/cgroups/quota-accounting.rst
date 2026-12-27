.. SPDX-License-Identifier: GPL-2.0-only

Control Groups (cgroups) & CPU Quota Accounting
===============================================

Subsystem Architecture
----------------------

The cgroups quota subsystem in ``crates/task/src/cgroups/quota.rs`` enforces per-group memory ceilings, accounts CPU ticks and tracks live task counts across ``CGROUP_TABLE`` entries.

Quota Limits & Memory Accounting
--------------------------------

* **Dynamic Limit Updates (``set_cgroup_limits``)**: Updates ``max_memory_bytes`` and ``max_cpu_shares`` for any active cgroup matched by name or numeric ID.
* **Memory Limit Check (``check_memory_limit``)**: Evaluates ``used_memory_bytes + requested_bytes <= max_memory_bytes`` against the active root cgroup and logs a warning via ``keira_core::pr_warn!`` when a limit is exceeded.
* **Memory Enforcement (``charge_cgroup_memory`` / ``charge_current_task_memory``)**: Charges anonymous ``mmap`` regions, heap growth via ``brk`` and ``exec`` stack pages against the owning task cgroup. Requests exceeding ``max_memory_bytes`` fail with ``ENOMEM`` and usage is released on unmap, shrink or task reap.
* **Weighted CPU Credit Scheduling**: ``refill_cgroup_credits()`` adds each active group's ``max_cpu_shares`` credit on every scheduler tick, bounded by ``MAX_CPU_CREDIT`` so at least one runnable group stays above the positive-credit gate during sustained overload. ``charge_cgroup_cpu_tick()`` charges the summed shares of currently runnable groups so a busy high-share group receives proportionally more CPU time than a low-share peer. ``cgroup_cpu_allowed()`` admits only groups with positive shares and positive remaining credit; zero-share groups are permanently excluded.
* **Tick Accounting**: Each scheduler tick increments the owning cgroup's ``cpu_ticks`` and records the group's weighted credit adjustment.
* **Task Membership Accounting**: Tracks each task's ``cgroup_id`` across spawn, fork and clone and decrements ``task_count`` when a task is reaped.
* **Global Statistics (``get_cgroup_stats``)**: Aggregates active cgroup count, cumulative used memory and total configured memory limits across ``CGROUP_TABLE``.
* **ProcFS Telemetry (``/proc/cgroups``)**: Reports cgroup ID, name, live task count, used and maximum memory in KiB, CPU shares, accumulated CPU ticks and current signed CPU credit via ``format_proc_cgroups``.
