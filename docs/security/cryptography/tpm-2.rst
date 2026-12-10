.. SPDX-License-Identifier: GPL-2.0-only

Trusted Platform Module 2.0 (TPM 2.0)
=====================================

Hardware Security Architecture
------------------------------

The TPM 2.0 interface driver in ``crates/crypto/src/tpm/`` (``hardware.rs``, ``pcr.rs`` and ``sealed.rs``) provides hardware cryptographic root-of-trust and secure boot measurements adhering to the TCG (Trusted Computing Group) TPM 2.0 specifications.

TCG TIS MMIO Interface
----------------------

The driver interacts with hardware and virtual TPM 2.0 devices via the TCG TPM Interface Specification (TIS) memory-mapped I/O window rooted at ``TPM_MMIO_BASE`` (``0xFED4_0000``):

* **Access Register (``TPM_REG_ACCESS``, ``0x0000``)**: Requests and verifies active locality ownership (``TPM_REG_ACCESS_REQUEST_USE``, ``TPM_REG_ACCESS_ACTIVE_LOCALITY``).
* **Status Register (``TPM_REG_STS``, ``0x0018``)**: Polls for command readiness, completion and error conditions.
* **Data FIFO (``TPM_REG_DATA_FIFO``, ``0x0024``)**: Staging window for binary TPM command and response byte streams.
* **Identity Registers (``TPM_REG_DID_VID``, ``0x0F00`` / ``TPM_REG_RID``, ``0x0F04``)**: Exposes hardware vendor, device and revision identifiers.

Platform Configuration Registers (PCR)
--------------------------------------

PCRs record cryptographic measurement digests across system bootstrap phases:

.. math::

   \text{PCR}[i] \leftarrow \text{SHA256}\big(\text{PCR}[i] \parallel \text{digest}\big)

This cumulative hash extension guarantees that any tampering with early kernel modules or boot binaries creates a distinct final measurement state, preventing unauthorized decryption of sealed cryptographic keys.
