.. SPDX-License-Identifier: GPL-2.0-only

In-Kernel TLS 1.3 Transport Security Engine
===========================================

RFC 8446 Compliance
-------------------

Keira features an in-kernel Transport Layer Security (TLS) engine in ``crates/net/src/tls/`` implementing RFC 8446 (TLS 1.3). It powers encrypted HTTPS traffic for the freestanding ``fetch`` client without requiring userland OpenSSL or external shared libraries.

Cryptographic Cipher Suites & Handshake
---------------------------------------

* **Supported Cipher**: ``TLS_CHACHA20_POLY1305_SHA256`` (``0x1303``) with 256-bit AEAD authenticated encryption.
* **Key Exchange**: Ephemeral Diffie-Hellman over Curve25519 (X25519).
* **Certificate Validation**: X.509 certificate parsing verifying validity periods, Subject Alternative Name (SAN) DNS and IPv4 extension fields.
* **Socket Integration**: Standard TCP streams upgrade to TLS using Vector 33 (``SYS_SOCKET`` with TLS mode flags).
