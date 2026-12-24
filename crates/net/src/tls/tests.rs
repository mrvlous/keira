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

//! Unit tests for RFC 8446 TLS 1.3 handshake, key schedule and X.509 validation.

#[cfg(test)]
mod test {
    use super::super::handshake::{build_hkdf_label, decrypt_tls13_record, encrypt_tls13_record};
    use super::super::keyschedule::{
        compute_finished_verify_data, derive_application_secrets, derive_handshake_secrets,
        expand_traffic_key_iv, verify_constant_time_32,
    };
    use super::super::record::*;
    use super::super::x509::{is_ipv4_literal, match_dns_pattern, verify_certificate_payload};

    #[test]
    fn test_tls_session_creation() {
        let session = TlsSession::new();
        assert_eq!(session.state, TlsState::Init);
        assert_ne!(session.client_random, [0u8; 32]);
        assert_ne!(session.client_public_key, [0u8; 32]);
    }

    #[test]
    fn test_hkdf_label_generation() {
        let mut buf = [0u8; 64];
        let label = b"test";
        let context = b"ctx";
        let len = build_hkdf_label(&mut buf, label, context, 16);
        assert_eq!(len, 2 + 1 + 4 + 1 + 3);
        assert_eq!(&buf[0..2], &16u16.to_be_bytes());
        assert_eq!(buf[2], 4);
        assert_eq!(&buf[3..7], b"test");
        assert_eq!(buf[7], 3);
        assert_eq!(&buf[8..11], b"ctx");
    }

    #[test]
    fn test_client_hello_formatting() {
        let mut session = TlsSession::new();
        let mut buf = [0u8; 512];
        let len = session.build_client_hello(&mut buf, "example.com");
        assert!(len > 50);
        assert_eq!(session.state, TlsState::ClientHelloSent);

        assert_eq!(buf[0], TLS_CONTENT_HANDSHAKE);
        assert_eq!(buf[1], TLS_VERSION_12[0]);
        assert_eq!(buf[2], TLS_VERSION_12[1]);
        assert_eq!(buf[5], 0x01);
    }

    #[test]
    fn test_client_hello_advertises_ecdsa_p384_signature_scheme() {
        let mut session = TlsSession::new();
        let mut buf = [0u8; 512];
        let len = session.build_client_hello(&mut buf, "api.ipify.org");

        let mut p = 5 + 4 + 2 + 32;
        let sid_len = buf[p] as usize;
        p += 1 + sid_len;
        let cs_len = u16::from_be_bytes([buf[p], buf[p + 1]]) as usize;
        p += 2 + cs_len;
        let comp_len = buf[p] as usize;
        p += 1 + comp_len;
        let ext_len = u16::from_be_bytes([buf[p], buf[p + 1]]) as usize;
        p += 2;
        let ext_end = (p + ext_len).min(len);

        let mut schemes = [0u16; 32];
        let mut scheme_count = 0usize;
        while p + 4 <= ext_end {
            let ext_type = u16::from_be_bytes([buf[p], buf[p + 1]]);
            let ext_data_len = u16::from_be_bytes([buf[p + 2], buf[p + 3]]) as usize;
            p += 4;
            let ext_data_end = (p + ext_data_len).min(ext_end);
            if ext_type == 0x000D && p + 2 <= ext_data_end {
                let list_len = u16::from_be_bytes([buf[p], buf[p + 1]]) as usize;
                let list_end = (p + 2 + list_len).min(ext_data_end);
                let mut q = p + 2;
                while q + 2 <= list_end && scheme_count < schemes.len() {
                    schemes[scheme_count] = u16::from_be_bytes([buf[q], buf[q + 1]]);
                    scheme_count += 1;
                    q += 2;
                }
            }
            p = ext_data_end;
        }

        assert!(scheme_count > 0, "signature_algorithms extension missing");
        let advertised = &schemes[..scheme_count];
        assert!(advertised.contains(&0x0403), "ECDSA P-256 SHA256 missing");
        assert!(advertised.contains(&0x0503), "ECDSA P-384 SHA384 missing");
        assert!(advertised.contains(&0x0805), "RSA-PSS SHA384 missing");
    }

    #[test]
    fn test_record_encryption_roundtrip() {
        let mut session = TlsSession::new();
        session.traffic_key = [0x42; 16];
        session.traffic_iv = [0x24; 12];

        let plaintext = b"Hello TLS 1.3 Secure World";
        let mut ciphertext = [0u8; 64];
        let (enc_len, tag) = session.encrypt_record(plaintext, &mut ciphertext);
        assert_eq!(enc_len, plaintext.len());

        let mut decrypted = [0u8; 64];
        let dec_res = session.decrypt_record_with_tag(&ciphertext[..enc_len], &tag, &mut decrypted);
        assert!(dec_res.is_ok());
        let dec_len = dec_res.unwrap();
        assert_eq!(dec_len, plaintext.len());
        assert_eq!(&decrypted[..dec_len], plaintext);

        let bad_tag = [0u8; 16];
        assert!(session
            .decrypt_record_with_tag(&ciphertext[..enc_len], &bad_tag, &mut decrypted)
            .is_err());
    }

    #[test]
    fn test_tls13_wire_aead_roundtrip_and_tamper_rejection() {
        let key = [0x11u8; 16];
        let iv = [0x22u8; 12];
        let mut tx_seq = 0u64;
        let mut rx_seq = 0u64;

        let msg = b"GET /api/status HTTP/1.1\r\nHost: keira\r\n\r\n";
        let mut plain_scratch = [0u8; 256];
        let mut wire = [0u8; 256];
        let wire_len = encrypt_tls13_record(
            &key,
            &iv,
            &mut tx_seq,
            TLS_CONTENT_APPLICATION_DATA,
            msg,
            &mut plain_scratch,
            &mut wire,
        )
        .expect("encrypt wire record");
        assert_eq!(tx_seq, 1);

        let mut hdr = [0u8; 5];
        hdr.copy_from_slice(&wire[..5]);
        let mut out_plain = [0u8; 256];
        let (ctype, plen) = decrypt_tls13_record(
            &key,
            &iv,
            &mut rx_seq,
            &hdr,
            &wire[5..wire_len],
            &mut out_plain,
        )
        .expect("decrypt wire record");
        assert_eq!(rx_seq, 1);
        assert_eq!(ctype, TLS_CONTENT_APPLICATION_DATA);
        assert_eq!(plen, msg.len());
        assert_eq!(&out_plain[..plen], msg);

        // Tamper one ciphertext byte and verify AEAD rejection
        wire[10] ^= 0xFF;
        let mut rx_seq_tamper = 0u64;
        assert!(decrypt_tls13_record(
            &key,
            &iv,
            &mut rx_seq_tamper,
            &hdr,
            &wire[5..wire_len],
            &mut out_plain,
        )
        .is_err());
    }

    #[test]
    fn test_rfc8446_key_schedule_and_finished_mac() {
        let shared = [0x5Au8; 32];
        let sh_hash = [0xA5u8; 32];
        let (hs_sec, c_hs, s_hs) = derive_handshake_secrets(&shared, &sh_hash);
        assert_ne!(c_hs, s_hs);
        let (c_key, c_iv) = expand_traffic_key_iv(&c_hs);
        let (s_key, s_iv) = expand_traffic_key_iv(&s_hs);
        assert_ne!(c_key, s_key);
        assert_ne!(c_iv, s_iv);

        let sf_hash = [0x3Cu8; 32];
        let (c_ap, s_ap) = derive_application_secrets(&hs_sec, &sf_hash);
        assert_ne!(c_ap, s_ap);

        let v1 = compute_finished_verify_data(&s_hs, &sf_hash);
        let v2 = compute_finished_verify_data(&s_hs, &sf_hash);
        assert!(verify_constant_time_32(&v1, &v2));
    }

    fn append_tlv(out: &mut [u8], pos: &mut usize, tag: u8, content: &[u8]) -> bool {
        if *pos + 2 + content.len() > out.len() {
            return false;
        }
        out[*pos] = tag;
        *pos += 1;
        if content.len() < 128 {
            out[*pos] = content.len() as u8;
            *pos += 1;
        } else if content.len() <= 0xFF {
            out[*pos] = 0x81;
            out[*pos + 1] = content.len() as u8;
            *pos += 2;
        } else {
            return false;
        }
        out[*pos..*pos + content.len()].copy_from_slice(content);
        *pos += content.len();
        true
    }

    fn build_name_content(cn: Option<&[u8]>) -> ([u8; 96], usize) {
        let mut out = [0u8; 96];
        let Some(cn) = cn else {
            return (out, 0);
        };
        let mut atv = [0u8; 48];
        let mut atv_len = 0;
        assert!(append_tlv(
            &mut atv,
            &mut atv_len,
            0x06,
            &[0x55, 0x04, 0x03]
        ));
        assert!(append_tlv(&mut atv, &mut atv_len, 0x0C, cn));

        let mut seq = [0u8; 64];
        let mut seq_len = 0;
        assert!(append_tlv(&mut seq, &mut seq_len, 0x30, &atv[..atv_len]));

        let mut set = [0u8; 80];
        let mut set_len = 0;
        assert!(append_tlv(&mut set, &mut set_len, 0x31, &seq[..seq_len]));
        out[..set_len].copy_from_slice(&set[..set_len]);
        (out, set_len)
    }

    fn build_san_extension(
        dns: Option<&[u8]>,
        ip: Option<[u8; 4]>,
        critical: bool,
    ) -> ([u8; 160], usize) {
        let mut general_names = [0u8; 96];
        let mut gn_len = 0;
        if let Some(dns) = dns {
            assert!(append_tlv(&mut general_names, &mut gn_len, 0x82, dns));
        }
        if let Some(ip) = ip {
            assert!(append_tlv(&mut general_names, &mut gn_len, 0x87, &ip));
        }
        let mut gn_seq = [0u8; 112];
        let mut gn_seq_len = 0;
        assert!(append_tlv(
            &mut gn_seq,
            &mut gn_seq_len,
            0x30,
            &general_names[..gn_len]
        ));

        let mut extension_body = [0u8; 128];
        let mut ext_body_len = 0;
        assert!(append_tlv(
            &mut extension_body,
            &mut ext_body_len,
            0x06,
            &[0x55, 0x1D, 0x11]
        ));
        if critical {
            assert!(append_tlv(
                &mut extension_body,
                &mut ext_body_len,
                0x01,
                &[0xFF]
            ));
        }
        assert!(append_tlv(
            &mut extension_body,
            &mut ext_body_len,
            0x04,
            &gn_seq[..gn_seq_len]
        ));

        let mut extension = [0u8; 144];
        let mut extension_len = 0;
        assert!(append_tlv(
            &mut extension,
            &mut extension_len,
            0x30,
            &extension_body[..ext_body_len]
        ));

        let mut extensions = [0u8; 160];
        let mut extensions_len = 0;
        assert!(append_tlv(
            &mut extensions,
            &mut extensions_len,
            0x30,
            &extension[..extension_len]
        ));
        (extensions, extensions_len)
    }

    fn build_certificate_message(
        cn: Option<&[u8]>,
        san_dns: Option<&[u8]>,
        san_ip: Option<[u8; 4]>,
        include_san: bool,
    ) -> ([u8; 512], usize) {
        let (name_content, name_len) = build_name_content(cn);

        let mut tbs_content = [0u8; 384];
        let mut tbs_len = 0;
        let mut version = [0u8; 8];
        let mut version_len = 0;
        assert!(append_tlv(&mut version, &mut version_len, 0x02, &[0x02]));
        assert!(append_tlv(
            &mut tbs_content,
            &mut tbs_len,
            0xA0,
            &version[..version_len]
        ));
        assert!(append_tlv(&mut tbs_content, &mut tbs_len, 0x02, &[0x01]));
        assert!(append_tlv(&mut tbs_content, &mut tbs_len, 0x30, &[]));
        assert!(append_tlv(&mut tbs_content, &mut tbs_len, 0x30, &[]));
        assert!(append_tlv(&mut tbs_content, &mut tbs_len, 0x30, &[]));
        assert!(append_tlv(
            &mut tbs_content,
            &mut tbs_len,
            0x30,
            &name_content[..name_len]
        ));
        assert!(append_tlv(&mut tbs_content, &mut tbs_len, 0x30, &[]));

        if include_san {
            let (extensions, extensions_len) = build_san_extension(san_dns, san_ip, true);
            assert!(append_tlv(
                &mut tbs_content,
                &mut tbs_len,
                0xA3,
                &extensions[..extensions_len]
            ));
        }

        let mut tbs = [0u8; 432];
        let mut tbs_tlv_len = 0;
        assert!(append_tlv(
            &mut tbs,
            &mut tbs_tlv_len,
            0x30,
            &tbs_content[..tbs_len]
        ));

        let mut cert_body = [0u8; 464];
        let mut cert_body_len = 0;
        cert_body[..tbs_tlv_len].copy_from_slice(&tbs[..tbs_tlv_len]);
        cert_body_len += tbs_tlv_len;
        assert!(append_tlv(&mut cert_body, &mut cert_body_len, 0x30, &[]));
        assert!(append_tlv(
            &mut cert_body,
            &mut cert_body_len,
            0x03,
            &[0x00]
        ));

        let mut cert = [0u8; 480];
        let mut cert_len = 0;
        assert!(append_tlv(
            &mut cert,
            &mut cert_len,
            0x30,
            &cert_body[..cert_body_len]
        ));

        let mut message = [0u8; 512];
        let entry_len = cert_len;
        let list_len = entry_len + 3;
        let mut msg_len = 0;
        message[msg_len] = 0;
        msg_len += 1;
        message[msg_len] = ((list_len >> 16) & 0xFF) as u8;
        message[msg_len + 1] = ((list_len >> 8) & 0xFF) as u8;
        message[msg_len + 2] = (list_len & 0xFF) as u8;
        msg_len += 3;
        message[msg_len] = ((entry_len >> 16) & 0xFF) as u8;
        message[msg_len + 1] = ((entry_len >> 8) & 0xFF) as u8;
        message[msg_len + 2] = (entry_len & 0xFF) as u8;
        msg_len += 3;
        message[msg_len..msg_len + cert_len].copy_from_slice(&cert[..cert_len]);
        msg_len += cert_len;
        (message, msg_len)
    }

    #[test]
    fn test_x509_dns_matching_and_ipv4_detection() {
        assert!(match_dns_pattern("api.ipify.org", "api.ipify.org"));
        assert!(match_dns_pattern("*.ipify.org", "api.ipify.org"));
        assert!(!match_dns_pattern("*.ipify.org", "sub.api.ipify.org"));
        assert!(!match_dns_pattern("*.ipify.org", ".ipify.org"));
        assert!(!match_dns_pattern("*.com", "example.com"));
        assert!(!match_dns_pattern("example.com", "evil.com"));

        assert!(is_ipv4_literal("10.0.2.2"));
        assert!(!is_ipv4_literal("icanhazip.com"));

        let (message, message_len) =
            build_certificate_message(Some(b"ignored.example"), Some(b"*.keira.org"), None, true);
        let mut cn_out = [0u8; 128];
        let mut cn_len = 0;
        let result = verify_certificate_payload(
            &message[..message_len],
            "net.keira.org",
            false,
            &mut cn_out,
            &mut cn_len,
        );
        assert!(result.is_ok(), "wildcard SAN failed: {:?}", result);
        assert_eq!(&cn_out[..cn_len], b"*.keira.org");
        assert!(verify_certificate_payload(
            &message[..message_len],
            "other.org",
            false,
            &mut cn_out,
            &mut cn_len
        )
        .is_err());
        assert!(verify_certificate_payload(
            &message[..message_len],
            "other.org",
            true,
            &mut cn_out,
            &mut cn_len
        )
        .is_ok());
    }

    #[test]
    fn test_certificate_san_is_authoritative_over_common_name() {
        let (message, message_len) =
            build_certificate_message(Some(b"api.ipify.org"), Some(b"evil.example"), None, true);
        let mut cn_out = [0u8; 128];
        let mut cn_len = 0;
        assert!(verify_certificate_payload(
            &message[..message_len],
            "api.ipify.org",
            false,
            &mut cn_out,
            &mut cn_len
        )
        .is_err());
    }

    #[test]
    fn test_certificate_common_name_fallback_without_san() {
        let (message, message_len) =
            build_certificate_message(Some(b"api.ipify.org"), None, None, false);
        let mut cn_out = [0u8; 128];
        let mut cn_len = 0;
        let result = verify_certificate_payload(
            &message[..message_len],
            "api.ipify.org",
            false,
            &mut cn_out,
            &mut cn_len,
        );
        assert!(result.is_ok(), "CN verification failed: {:?}", result);
        assert_eq!(&cn_out[..cn_len], b"api.ipify.org");
        assert!(verify_certificate_payload(
            &message[..message_len],
            "evil.example",
            false,
            &mut cn_out,
            &mut cn_len
        )
        .is_err());
    }

    #[test]
    fn test_certificate_malformed_der_is_rejected() {
        let (message, message_len) =
            build_certificate_message(Some(b"api.ipify.org"), Some(b"api.ipify.org"), None, true);
        let mut cn_out = [0u8; 128];
        let mut cn_len = 0;
        assert!(verify_certificate_payload(
            &message[..message_len - 1],
            "api.ipify.org",
            true,
            &mut cn_out,
            &mut cn_len
        )
        .is_err());

        // Corrupt the outer DER sequence length so structural parsing must fail even when
        // hostname enforcement is disabled.
        let mut bad_der = message;
        bad_der[10] = 0x7F;
        assert!(verify_certificate_payload(
            &bad_der[..message_len],
            "api.ipify.org",
            true,
            &mut cn_out,
            &mut cn_len
        )
        .is_err());
    }

    #[test]
    fn test_tls13_seq_exhaustion_and_legacy_auth() {
        let key = [0x11u8; 16];
        let iv = [0x22u8; 12];
        let mut plain_scratch = [0u8; 64];
        let mut wire = [0u8; 64];
        let mut exhausted_seq = u64::MAX;
        assert!(encrypt_tls13_record(
            &key,
            &iv,
            &mut exhausted_seq,
            TLS_CONTENT_APPLICATION_DATA,
            b"abc",
            &mut plain_scratch,
            &mut wire,
        )
        .is_err());

        let sess = TlsSession::new();
        let mut out = [0u8; 16];
        assert!(sess.decrypt_record(b"forged", &mut out).is_err());
    }

    #[test]
    fn test_verify_certificate_ipv4_san() {
        let (message, message_len) =
            build_certificate_message(None, None, Some([1, 1, 1, 1]), true);
        let mut cn_out = [0u8; 128];
        let mut cn_len = 0;
        let result = verify_certificate_payload(
            &message[..message_len],
            "1.1.1.1",
            false,
            &mut cn_out,
            &mut cn_len,
        );
        assert!(result.is_ok(), "IP SAN failed: {:?}", result);
        assert!(verify_certificate_payload(
            &message[..message_len],
            "8.8.8.8",
            false,
            &mut cn_out,
            &mut cn_len
        )
        .is_err());
    }
}
