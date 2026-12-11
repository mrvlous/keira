.. SPDX-License-Identifier: GPL-2.0-only

Milestones 71-73: Wireless, Hardening & Pure Kernel ``v0.11.0``
===============================================================

The ``v0.11.0`` cycle extends Keira Kernel from a wired-only network stack and
early Ring 0/Ring 3 bring-up into a hardened, dual-architecture freestanding
monolithic kernel verified by automated end-to-end QEMU test suites.

Milestone 71: Bare-Metal Wireless Stack & ``iw`` Utility
--------------------------------------------------------

- **Hardware Drivers**: Added PCIe probing and frame/MMIO plumbing for Intel
  ``iwlwifi`` and Atheros ``ath9k`` wireless adapters alongside existing wired
  and loopback drivers.
- **802.11 & CCMP**: Implemented IEEE 802.11 MAC framing, AES-CCMP cipher
  bounds checks and userland ``iw`` control diagnostics.

Milestone 72: Ring 0 Concurrency, VMM & Network Hardening
---------------------------------------------------------

- **Filesystem & Page Cache**: Decoupled ``EXT4_LOCK`` from dirty page eviction
  and hardened ``[kflushd]`` writeback plus FAT cluster/sector cache bounds.
- **SMP, VMM & Syscalls**: Added per-core TSS loading with deferred AP
  synchronization, generation-based TLB shootdowns, W^X demand-paging and CoW
  guards, futex queue locking, ``io_uring`` ring cleanup and signal/``exec``/``lseek``
  validation.
- **Crypto & Networking**: Fixed X25519 reduction and zero-point handling, TPM
  nonce/AAD bounds, DNS compression pointer parsing and TLS 1.3 handshake
  session reset.

Milestone 73: Toolchain Stabilization & Pure Kernel ``v0.11.0``
---------------------------------------------------------------

- **Userland & ``kcc``**: Added futex-backed heap locking in ``libc``, fixed
  ``strncpy``, ``pthread_self``/``pthread_exit`` and recursive mutex depth,
  repaired ``kcc`` global array indexing and short-circuit ``&&``/``||`` plus
  hardened ``sh``, ``fetch`` and coreutils.
- **Pure Kernel Hygiene**: Standardized Linux-style SPDX configuration headers,
  purged residual OS/distro terminology and verified 4/4 QEMU E2E profiles
  (``x86_64`` and ``i686`` bare + full).
