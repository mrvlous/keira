.. SPDX-License-Identifier: GPL-2.0-only

HMAC-SHA256 Message Authentication Codes
========================================

Specification & Construction
----------------------------

The HMAC module in ``crates/crypto/src/hash/hmac.rs`` implements Keyed-Hashing for Message Authentication (HMAC) following RFC 2104, utilizing the cryptographic SHA-256 hash function.

Mathematical Definition
-----------------------

Given a secret key :math:`K` and message :math:`M`:

.. math::

   \text{HMAC}(K, M) = \text{SHA256}\big((K \oplus \text{opad}) \parallel \text{SHA256}((K \oplus \text{ipad}) \parallel M)\big)

Where:

* :math:`\text{ipad}` is the inner padding byte (``0x36``) repeated 64 times across the block size.
* :math:`\text{opad}` is the outer padding byte (``0x5C``) repeated 64 times across the block size.

Key Derivation & Session Authentication
---------------------------------------

HMAC-SHA256 serves as the underlying pseudorandom function (PRF) for the HMAC-based Extract-and-Expand Key Derivation Function (HKDF) in RFC 8446 (TLS 1.3), deriving handshake traffic keys, server secrets and client finished verification tags.
