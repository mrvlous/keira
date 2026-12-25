.. SPDX-License-Identifier: GPL-2.0-only

Anonymous Swap Pager & Memory Reclamation
=========================================

Overview & Paging Policy
------------------------

The virtual memory subsystem in ``crates/mem/src/vmm/`` coordinates clean page-cache reclamation when physical memory pressure exceeds configured watermarks.

Current Reclamation Workflow
-----------------------------

1. **Scanning**: The background memory reclamation daemon (``[kswapd0]``) evaluates memory pressure via zone watermarks and triggers cache eviction when below the low threshold.
2. **Clean Cache Eviction**: ``kswapd_step()`` invokes ``keira_fs::cache::evict_clean_pages`` for the target page budget, returning reclaimed frames to the PMM pool.
3. **Swap Slot Accounting**: ``crates/mem/src/swap/pager.rs`` currently provides swap device selection, swap slot bitmap allocation and swap statistics telemetry. Anonymous page serialization to a backing block device and PTE swap-in markers are not yet implemented and remain planned work.
