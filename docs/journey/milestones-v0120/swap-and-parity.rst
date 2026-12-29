.. SPDX-License-Identifier: GPL-2.0-only

Milestones 74-76: Swap, Ext4 Links & Dual-Architecture ``v0.12.0``
==================================================================

The ``v0.12.0`` cycle extends Keira Kernel with a persistent swap backend,
EXT4 multi-level extents and hard links, weighted cGroup CPU scheduling,
io_uring and fork parity on the flat-memory i686 profile and a final
hardening sweep verified across both architectures.

Milestone 74: Swap Backend & Ext4 Extent Tree
---------------------------------------------

- **Swap Backend**: Added the persistent ``swap.img`` volume, the
  ``SWAPSPACE2`` header validator, software PTE swap markers, anonymous
  page swap-out and swap-in plus ``/proc/vmstat`` swap counters.
- **Ext4 Extents & Hard Links**: Implemented multi-level extent tree
  traversal, the hard link lifecycle behind ``SYS_LINK`` (vector 115)
  and ordered data-before-metadata writeback barriers.
- **Coreutils**: Added the ``cp``, ``mv``, ``ln``, ``sort`` and ``tee``
  Ring 3 utilities with shell scripting and E2E coverage.

Milestone 75: cGroup Quotas & Flat-Memory i686 Parity
-----------------------------------------------------

- **cGroups**: Enforced memory and CPU quotas, weighted CPU credit
  scheduling and ``/proc/cgroups`` telemetry.
- **i686 Parity**: Implemented flat-memory ``fork`` and ``clone`` through
  per-slot process image snapshots, exposed ``io_uring`` on the non-paging
  target and enabled the ``fork``, thread and IPC userland cases on i686.
- **Syscall Hardening**: Bounded user string reads, per-task seccomp state
  and ``RLIMIT_NPROC`` enforcement.

Milestone 76: Drivers, Diagnostics & ``v0.12.0`` Polish
-------------------------------------------------------

- **Console & RTC**: Programmed the CMOS RTC into 24-hour mode and replaced
  the no-op VGA text-mode pointer with a saved-cell overlay.
- **Diagnostics**: Retired the no-op x86_64 scheduler shims and the explicit
  vector 17 ``ENOSYS`` arm so unassigned vectors fall through the default path.
- **Verification**: Verified 4/4 QEMU E2E profiles (``x86_64`` and ``i686``
  bare + full) with supervisor commands, ``kcc``, fetch and ``e2fsck`` checks.
