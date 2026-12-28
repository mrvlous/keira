.. SPDX-License-Identifier: GPL-2.0-only

Anonymous Swap Pager & Memory Reclamation
=========================================

Overview & Paging Policy
------------------------

The swap subsystem in ``crates/mem/src/swap/`` and ``crates/mem/src/vmm/`` provides disk-backed anonymous page swapping coordinated with physical memory reclamation. Anonymous swap-out and swap-in require the paging ``x86_64`` target; the flat-memory ``i686`` profile builds the slot manager and signature validation but has no page tables to swap.

Swap Slot Manager & Persistent Backend
--------------------------------------

1. **Slot Bitmap**: ``crates/mem/src/swap/pager.rs`` manages up to ``MAX_SWAP_SLOTS`` 4 KiB swap slots with a bitmap allocator and live swap-in and swap-out telemetry.
2. **Block Backend Hooks**: ``register_swap_backend()`` installs 4 KiB page read and write callbacks over a block device. The storage initialization registers a dedicated AHCI swap volume as ``ahci2`` and activates swap during boot when present.
3. **Swap Header**: Backend page ``0`` (the first 4 KiB) holds the ``SWAPSPACE2`` v1 signature in bytes ``4086..4096`` and the declared last usable page index in bytes ``1028..1032``. ``swapon()`` rejects a missing or invalid signature or a header declaring zero pages and bounds usable slots by both the header declaration and backend capacity. ``make disk`` initializes the 16 MiB ``swap.img`` with ``mkswap -q``.
4. **Page I/O**: ``write_swap_page()`` and ``read_swap_page()`` serialize a full 4 KiB anonymous page to eight 512-byte sectors at backend page ``slot + 1`` because page ``0`` is reserved for the swap header.

Swap-Out and Swap-In Workflow
-----------------------------

1. **Swap-Out**: ``swap_out_page()`` in ``crates/mem/src/vmm/fault.rs`` allocates a swap slot, checks that the page is not shared or CoW, writes the page to the swap backend, writes a non-present software swap PTE with ``PAGE_SWAP`` and the slot index and releases the physical frame.
2. **Swap-In**: When a process touches a swapped page, the ``#PF`` handler detects ``is_swap_pte()``, allocates a frame, reads the page from its slot restores the original protection bits as a present PTE and frees the slot.
3. **Explicit Page-Out**: ``madvise(MADV_PAGEOUT)`` walks the requested anonymous VMA range and swaps out resident pages individually.
4. **Reclamation**: ``[kswapd0]`` first evicts clean page cache pages through ``evict_clean_pages``; when swap is active and the clean-cache budget is not fully reclaimed it scans anonymous VMAs and swaps out resident pages up to the remaining pressure budget.
5. **Clone Preservation**: ``clone_user_address_space()`` and ``clone_user_address_space_cow()`` in ``crates/mem/src/vmm/clone.rs`` duplicate each parent software swap PTE into a fresh swap slot for the child so tearing down either address space releases only its own slot.
6. **Teardown**: Process page-table cleanup and ``munmap`` free any remaining swap slots referenced by software swap PTEs and ``swapoff`` refuses to disable swap while slots are still allocated.

Observability
-------------

``/proc/meminfo`` reports ``SwapTotal`` and ``SwapFree`` in KiB. ``/proc/vmstat`` exposes ``pswpin`` and ``pswpout`` counters alongside existing fault statistics and ``get_kswapd_telemetry()`` exposes pressure scan and reclaimed page counters.
