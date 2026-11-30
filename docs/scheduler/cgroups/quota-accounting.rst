.. SPDX-License-Identifier: GPL-2.0-only

Control Groups (cgroups) & CPU Quota Accounting
===============================================

Subsystem Architecture
----------------------

The cgroups subsystem in ``crates/task/src/scheduler/`` allows tasks to be organized into hierarchical resource control groups, enforcing deterministic CPU bandwidth limits and preventing individual processes from monopolizing multi-core processor capacity.

Bandwidth Quotas & Accounting
-----------------------------

* **CPU Period (``cpu.cfs_period_us``)**: Total measurement time window (typically 100,000 microseconds / 100 ms).
* **CPU Quota (``cpu.cfs_quota_us``)**: Maximum cumulative execution time permitted for all tasks within the group during each period.
* **Throttling Enforcement**: When cumulative runtime ticks exceed the allotted quota, member tasks are transitioned out of the active runqueue until the start of the next quota period, guaranteeing fair-share scheduling across independent process groups.
