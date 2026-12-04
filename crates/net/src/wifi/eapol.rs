// SPDX-License-Identifier: GPL-2.0-only
//
// Copyright (C) 2026 Moh. Ananda Firmansyah Putra
//
// This program is free software; you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation; version 2 of the License.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.

//! IEEE 802.11i WPA2-PSK EAPOL 4-Way Handshake key derivation and MIC verification.

use keira_crypto::hmac_sha1;

/// Pairwise Transient Key (PTK) derived from PMK, STA/AP MACs and Anonce/Snonce.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PairwiseTransientKey {
    /// Key Confirmation Key (16 bytes) used for EAPOL-Key MIC verification.
    pub kck: [u8; 16],
    /// Key Encryption Key (16 bytes) used to unwrap GTK.
    pub kek: [u8; 16],
    /// Temporal Key (16 bytes) used for AES-128-CCMP data frame encryption.
    pub tk: [u8; 16],
}

/// Derives the 48-byte WPA2-PSK PTK using IEEE 802.11i PRF-384 over HMAC-SHA1.
pub fn derive_ptk(
    pmk: &[u8; 32],
    aa: &[u8; 6],
    spa: &[u8; 6],
    anonce: &[u8; 32],
    snonce: &[u8; 32],
) -> PairwiseTransientKey {
    let label = b"Pairwise key expansion";
    // Data: label (22B) + 0x00 + min(AA,SPA) + max(AA,SPA) + min(Anonce,Snonce) + max(Anonce,Snonce) + counter
    let mut msg = [0u8; 100];
    msg[..22].copy_from_slice(label);
    msg[22] = 0x00;

    if aa <= spa {
        msg[23..29].copy_from_slice(aa);
        msg[29..35].copy_from_slice(spa);
    } else {
        msg[23..29].copy_from_slice(spa);
        msg[29..35].copy_from_slice(aa);
    }

    if anonce <= snonce {
        msg[35..67].copy_from_slice(anonce);
        msg[67..99].copy_from_slice(snonce);
    } else {
        msg[35..67].copy_from_slice(snonce);
        msg[67..99].copy_from_slice(anonce);
    }

    let mut out = [0u8; 60];
    for counter in 0u8..3 {
        msg[99] = counter;
        let digest = hmac_sha1(pmk, &msg);
        out[counter as usize * 20..counter as usize * 20 + 20].copy_from_slice(&digest);
    }

    let mut ptk = PairwiseTransientKey {
        kck: [0u8; 16],
        kek: [0u8; 16],
        tk: [0u8; 16],
    };
    ptk.kck.copy_from_slice(&out[0..16]);
    ptk.kek.copy_from_slice(&out[16..32]);
    ptk.tk.copy_from_slice(&out[32..48]);
    ptk
}

/// Verifies an EAPOL-Key HMAC-SHA1-128 MIC (first 16 bytes of HMAC-SHA1) in constant time.
pub fn eapol_verify_mic(kck: &[u8; 16], eapol_frame_zeroed_mic: &[u8], mic: &[u8; 16]) -> bool {
    let tag = hmac_sha1(kck, eapol_frame_zeroed_mic);
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= tag[i] ^ mic[i];
    }
    diff == 0
}
