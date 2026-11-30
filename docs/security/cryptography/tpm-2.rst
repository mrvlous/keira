.. SPDX-License-Identifier: GPL-2.0-only

Trusted Platform Module 2.0 (TPM 2.0)
=====================================

Hardware Security Architecture
------------------------------

The TPM 2.0 interface driver in ``crates/arch/src/virt/tpm2.rs`` provides hardware cryptographic root-of-trust and secure boot measurements adhering to the TCG (Trusted Computing Group) TPM 2.0 specifications.

Command Response Buffer (CRB) Interface
---------------------------------------

The driver interacts with hardware and virtual TPM 2.0 devices via the Command Response Buffer (CRB) memory-mapped interface:

* **Control Register (``TPM_CRB_CTRL_REQ``)**: Asserts command execution requests.
* **Status Register (``TPM_CRB_CTRL_STS``)**: Polls for command completion and error conditions.
* **Buffer Memory (``TPM_CRB_DATA_BUFFER``)**: Staging window for binary TPM command and response structures.

Platform Configuration Registers (PCR)
--------------------------------------

PCRs record cryptographic measurement digests across system bootstrap phases:

.. math::

   \text{PCR}[i] \leftarrow \text{SHA256}\big(\text{PCR}[i] \parallel \text{digest}\big)

This cumulative hash extension guarantees that any tampering with early kernel modules or boot binaries creates a distinct final measurement state, preventing unauthorized decryption of sealed cryptographic keys.
