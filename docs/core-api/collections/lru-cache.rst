.. SPDX-License-Identifier: GPL-2.0-only

Least Recently Used (LRU) Cache Container
=========================================

Collection Overview
-------------------

The LRU cache container in ``crates/core/src/collections/lru.rs`` provides fixed-capacity, :math:`O(1)` key-value storage with automatic Least Recently Used eviction.

Internal Data Structures
------------------------

The collection avoids dynamic heap allocation by employing fixed static arrays and doubly-linked index lists:

* **Key-Value Store**: Array of cache entries holding keys, payload values and active state flags.
* **Doubly-Linked List Pointers**: Array of previous and next entry indices tracking chronological access order.
* **Head & Tail Pointers**: The head points to the most recently accessed entry, while the tail points to the least recently accessed entry.

Eviction & Access Operations
----------------------------

1. **Lookup (``get``)**: Searches for the key. If found, the entry is unlinked from its current position and spliced to the head of the list, marking it as most recently accessed.
2. **Insertion (``insert``)**: If the key already exists, its value is updated and moved to the head. If the cache is full, the tail entry is evicted, its slot reused for the new key-value pair and placed at the head in :math:`O(1)` time.
