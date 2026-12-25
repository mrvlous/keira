.. SPDX-License-Identifier: GPL-2.0-only

Control Groups (cgroups) & CPU Quota Accounting
===============================================

Subsystem Architecture
----------------------

The cgroups quota subsystem in ``crates/task/src/cgroups/quota.rs`` maintains per-group memory ceiling metadata, quota accounting helpers and CPU share limits across ``CGROUP_TABLE`` entries.

Quota Limits & Memory Accounting
--------------------------------

* **Dynamic Limit Updates (``set_cgroup_limits``)**: Updates ``max_memory_bytes`` and ``max_cpu_shares`` for any active cgroup matched by name or numeric ID.
* **Memory Limit Check (``check_memory_limit``)**: Evaluates ``used_memory_bytes + requested_bytes <= max_memory_bytes`` against the active root cgroup and logs a warning via ``keira_core::pr_warn!`` when a limit is exceeded. The quota helper is available for scheduler and PMM callers; automatic allocation-path enforcement is tracked as future work.
* **Global Statistics (``get_cgroup_stats``)**: Aggregates active cgroup count, cumulative used memory and total configured memory limits across ``CGROUP_TABLE``.
