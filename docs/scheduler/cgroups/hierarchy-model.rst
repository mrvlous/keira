.. SPDX-License-Identifier: GPL-2.0-only

Control Groups (cgroups) Hierarchy & Namespace Isolation
========================================================

Hierarchical Namespace Structure
--------------------------------

The cgroups subsystem in ``crates/task/src/scheduler/`` organizes processes into a tree-structured control hierarchy. Constraints configured on ancestor nodes propagate down to child groups and member tasks:

* **Root Group (``/``)**: Encompasses all tasks in the operating system, establishing global memory caps and CPU bandwidth ceilings.
* **System Services (``/sys``)**: Houses foundational background kernel daemons (``kthreadd``, ``kswapd0`` and ``kflushd``), ensuring guaranteed scheduling slices for paging and page cache writeback.
* **Userland Workloads (``/user``)**: Encompasses interactive shells and Ring 3 child processes, applying strict resource limits to prevent denial-of-service conditions.

Subsystem Controllers
---------------------

1. **CPU Controller (``cpu``)**: Regulates time quantum distribution using completely fair bandwidth accounting.
2. **Memory Controller (``memory``)**: Tracks physical frame allocations, enforcing resident set size limits and triggering swap reclamation when thresholds are reached.
3. **PID Controller (``pids``)**: Caps the maximum number of concurrent task threads within a subtree, mitigating fork-bomb exploits.
