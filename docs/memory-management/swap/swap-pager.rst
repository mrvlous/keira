.. SPDX-License-Identifier: GPL-2.0-only

Anonymous Swap Pager & Memory Reclamation
=========================================

Overview & Paging Policy
------------------------

The virtual memory subsystem in ``crates/mem/src/vmm/`` coordinates anonymous memory reclamation when physical memory pressure exceeds configured watermarks.

Reclamation Workflow
--------------------

1. **Scanning**: The background memory reclamation daemon (``[kswapd0]``) scans active process page tables, identifying unpinned anonymous pages that have not been referenced recently.
2. **Page Eviction**: Dirty anonymous pages are serialized to the dedicated swap partition or swap file block devices.
3. **PTE Swap Markers**: The Page Table Entry (PTE) is overwritten with a swap identifier encoding the backing storage sector and cleared present bit. Subsequent access attempts trigger hardware page faults (``#PF``), signaling the kernel to page the data back into an available physical frame.
