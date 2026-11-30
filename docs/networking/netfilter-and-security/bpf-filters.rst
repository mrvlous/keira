.. SPDX-License-Identifier: GPL-2.0-only

In-Kernel Berkeley Packet Filter Engine (BPF)
=============================================

Overview & Virtual Machine
--------------------------

The kernel includes a bytecode interpreter in ``crates/net/src/filter/bpf.rs`` implementing classic Berkeley Packet Filter (cBPF) architecture.

Instruction Set & Execution
---------------------------

The BPF engine evaluates filtering programs against incoming raw network packets:

* **Accumulator & Index Registers**: 32-bit registers for mathematical arithmetic and memory addressing.
* **Packet Offset Addressing**: Direct and indirect addressing modes to extract IP, TCP and UDP header fields without copying packet payloads.
* **Deterministic Execution Limits**: The interpreter enforces a maximum instruction count limit (256 instructions) per packet to prevent infinite loops and CPU stalls during interrupt handling.
