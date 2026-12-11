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

//! AES-128-CCMP (RFC 3610 AES-CCM with 8-byte MIC) for IEEE 802.11i WPA2 data frames.

use crate::cipher::aes::Aes128;

fn ccm_cbc_mac(cipher: &Aes128, nonce: &[u8; 13], aad: &[u8], plaintext: &[u8]) -> [u8; 8] {
    let mut b0 = [0u8; 16];
    // Flags: Adata (bit 6) if aad non-empty, M'=3 (8-byte MIC -> (8-2)/2 << 3 = 0x18), L'=1 (2-byte len)
    b0[0] = (if !aad.is_empty() { 0x40 } else { 0x00 }) | 0x18 | 0x01;
    b0[1..14].copy_from_slice(nonce);
    let plen = plaintext.len() as u16;
    b0[14..16].copy_from_slice(&plen.to_be_bytes());

    let mut x = b0;
    cipher.encrypt_block(&mut x);

    if !aad.is_empty() {
        let mut blk = [0u8; 16];
        let alen = aad.len() as u16;
        blk[0..2].copy_from_slice(&alen.to_be_bytes());
        let first_copy = aad.len().min(14);
        blk[2..2 + first_copy].copy_from_slice(&aad[..first_copy]);
        for i in 0..16 {
            x[i] ^= blk[i];
        }
        cipher.encrypt_block(&mut x);

        let mut off = first_copy;
        while off < aad.len() {
            let mut ablk = [0u8; 16];
            let chunk = (aad.len() - off).min(16);
            ablk[..chunk].copy_from_slice(&aad[off..off + chunk]);
            for i in 0..16 {
                x[i] ^= ablk[i];
            }
            cipher.encrypt_block(&mut x);
            off += chunk;
        }
    }

    let mut off = 0;
    while off < plaintext.len() {
        let mut pblk = [0u8; 16];
        let chunk = (plaintext.len() - off).min(16);
        pblk[..chunk].copy_from_slice(&plaintext[off..off + chunk]);
        for i in 0..16 {
            x[i] ^= pblk[i];
        }
        cipher.encrypt_block(&mut x);
        off += chunk;
    }

    let mut mic = [0u8; 8];
    mic.copy_from_slice(&x[..8]);
    mic
}

/// Encrypts `plaintext` with AES-128-CCMP, writing ciphertext into `out` and returning the 8-byte MIC.
pub fn aes128_ccmp_encrypt(
    key: &[u8; 16],
    nonce: &[u8; 13],
    plaintext: &[u8],
    aad: &[u8],
    out: &mut [u8],
) -> Result<[u8; 8], &'static str> {
    if out.len() < plaintext.len() {
        return Err("CCMP output buffer smaller than plaintext");
    }
    if plaintext.len() > u16::MAX as usize || aad.len() >= 0xFF00 {
        return Err("CCMP input exceeds RFC 3610 length bounds");
    }
    let cipher = Aes128::new(key);
    let mut mic = ccm_cbc_mac(&cipher, nonce, aad, plaintext);

    let mut ctr0 = [0u8; 16];
    ctr0[0] = 0x01; // L' = 1
    ctr0[1..14].copy_from_slice(nonce);
    let mut s0 = ctr0;
    cipher.encrypt_block(&mut s0);
    for i in 0..8 {
        mic[i] ^= s0[i];
    }

    let mut off = 0;
    let mut counter = 1u16;
    while off < plaintext.len() {
        let mut ctr = ctr0;
        ctr[14..16].copy_from_slice(&counter.to_be_bytes());
        let mut ks = ctr;
        cipher.encrypt_block(&mut ks);
        let chunk = (plaintext.len() - off).min(16);
        for i in 0..chunk {
            out[off + i] = plaintext[off + i] ^ ks[i];
        }
        off += chunk;
        if off < plaintext.len() {
            counter = counter
                .checked_add(1)
                .ok_or("CCMP 16-bit block counter overflow")?;
        }
    }

    Ok(mic)
}

/// Decrypts `ciphertext` with AES-128-CCMP and verifies the 8-byte MIC in constant time.
pub fn aes128_ccmp_decrypt(
    key: &[u8; 16],
    nonce: &[u8; 13],
    ciphertext: &[u8],
    aad: &[u8],
    mic: &[u8; 8],
    out: &mut [u8],
) -> bool {
    if out.len() < ciphertext.len() || ciphertext.len() > u16::MAX as usize || aad.len() >= 0xFF00 {
        return false;
    }
    let cipher = Aes128::new(key);

    let mut ctr0 = [0u8; 16];
    ctr0[0] = 0x01;
    ctr0[1..14].copy_from_slice(nonce);

    let mut off = 0;
    let mut counter = 1u16;
    while off < ciphertext.len() {
        let mut ctr = ctr0;
        ctr[14..16].copy_from_slice(&counter.to_be_bytes());
        let mut ks = ctr;
        cipher.encrypt_block(&mut ks);
        let chunk = (ciphertext.len() - off).min(16);
        for i in 0..chunk {
            out[off + i] = ciphertext[off + i] ^ ks[i];
        }
        off += chunk;
        if off < ciphertext.len() {
            let Some(next) = counter.checked_add(1) else {
                return false;
            };
            counter = next;
        }
    }

    let mut s0 = ctr0;
    cipher.encrypt_block(&mut s0);
    let mut calc_mic = ccm_cbc_mac(&cipher, nonce, aad, &out[..ciphertext.len()]);
    for i in 0..8 {
        calc_mic[i] ^= s0[i];
    }

    let mut diff = 0u8;
    for i in 0..8 {
        diff |= calc_mic[i] ^ mic[i];
    }
    if diff != 0 {
        out[..ciphertext.len()].fill(0);
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aes128_ccmp_roundtrip_and_tamper() {
        let key = [0x42u8; 16];
        let nonce = [0x11u8; 13];
        let aad = b"802.11-MAC-AAD";
        let pt = b"Keira IEEE 802.11i CCMP payload";
        let mut ct = [0u8; 31];
        let mic = aes128_ccmp_encrypt(&key, &nonce, pt, aad, &mut ct).expect("ccmp encrypt");

        let mut dec = [0u8; 31];
        assert!(aes128_ccmp_decrypt(&key, &nonce, &ct, aad, &mic, &mut dec));
        assert_eq!(&dec, pt);

        let mut bad_mic = mic;
        bad_mic[0] ^= 1;
        assert!(!aes128_ccmp_decrypt(
            &key, &nonce, &ct, aad, &bad_mic, &mut dec
        ));
        assert_eq!(dec, [0u8; 31]);
    }
}
