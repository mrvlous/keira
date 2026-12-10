.. SPDX-License-Identifier: GPL-2.0-only

Control Groups (cgroups) & CPU Quota Accounting
===============================================

Subsystem Architecture
----------------------

The cgroups quota subsystem in ``crates/task/src/cgroups/quota.rs`` enforces per-group memory ceilings and tracks CPU share limits across ``CGROUP_TABLE`` entries.

Quota Limits & Memory Accounting
--------------------------------

* **Dynamic Limit Updates (``set_cgroup_limits``)**: Updates ``max_memory_bytes`` and ``max_cpu_shares`` for any active cgroup matched by name or numeric ID.
* **Memory Enforcement (``check_memory_limit``)**: Verifies ``used_memory_bytes + requested_bytes <= max_memory_bytes`` against the active root cgroup before granting allocations, logging a warning via ``keira_core::pr_warn!`` when a limit is exceeded.
* **Global Statistics (``get_cgroup_stats``)**: Aggregates active cgroup count, cumulative used memory and total configured memory limits across ``CGROUP_TABLE``.
