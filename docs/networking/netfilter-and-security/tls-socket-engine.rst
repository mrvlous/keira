.. SPDX-License-Identifier: GPL-2.0-only

In-Kernel TLS 1.3 Transport Security Engine
===========================================

RFC 8446 Compliance
-------------------

Keira features an in-kernel Transport Layer Security (TLS) engine in ``crates/net/src/tls/`` implementing RFC 8446 (TLS 1.3). It powers encrypted HTTPS traffic for the freestanding ``fetch`` client without requiring userland OpenSSL or external shared libraries.

Cryptographic Cipher Suites & Handshake
---------------------------------------

* **Supported Cipher**: ``TLS_AES_128_GCM_SHA256`` (``0x1301``) with 128-bit AES-GCM AEAD authenticated encryption and SHA-256 transcript hashing.
* **Key Exchange**: Ephemeral Diffie-Hellman over Curve25519 (X25519).
* **Session Capacity**: Up to 8 concurrent ``TlsSession`` slots (``MAX_TLS_SESSIONS``) with 16384-byte staging buffers (``TLS_BUF_CAP``).
* **Certificate Validation**: Structured DER X.509 certificate parsing verifying Subject Alternative Name (SAN) DNS and IPv4 extension fields, with Common Name fallback only when no SAN extension is present.
* **Socket Integration**: Standard TCP streams upgrade to TLS using Vector 33 (``SYS_TLS_CONNECT``).
