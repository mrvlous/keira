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

//! Lightweight DER ASN.1 X.509 certificate metadata and SAN DNS validator.

const OID_COMMON_NAME: [u8; 3] = [0x55, 0x04, 0x03];
const OID_SUBJECT_ALT_NAME: [u8; 3] = [0x55, 0x1D, 0x11];

const TAG_BOOLEAN: u8 = 0x01;
const TAG_INTEGER: u8 = 0x02;
const TAG_OCTET_STRING: u8 = 0x04;
const TAG_OID: u8 = 0x06;
const TAG_UTF8_STRING: u8 = 0x0C;
const TAG_TELETEX_STRING: u8 = 0x14;
const TAG_PRINTABLE_STRING: u8 = 0x13;
const TAG_IA5_STRING: u8 = 0x16;
const TAG_SEQUENCE: u8 = 0x30;
const TAG_SET: u8 = 0x31;
const TAG_CONTEXT_0: u8 = 0xA0;
const TAG_CONTEXT_3: u8 = 0xA3;
const TAG_DNS_NAME: u8 = 0x82;
const TAG_IP_ADDRESS: u8 = 0x87;

/// Read an ASN.1 DER length starting at `pos` returning `(len, next_pos)`.
fn read_der_len(data: &[u8], pos: usize) -> Option<(usize, usize)> {
    let first = *data.get(pos)?;
    if (first & 0x80) == 0 {
        return Some((first as usize, pos.checked_add(1)?));
    }

    let num_octets = (first & 0x7F) as usize;
    if num_octets == 0 || num_octets > 4 {
        return None;
    }
    let content_pos = pos.checked_add(1)?;
    let hdr_end = content_pos.checked_add(num_octets)?;
    if hdr_end > data.len() || *data.get(content_pos)? == 0 {
        return None;
    }

    let mut len = 0usize;
    for offset in 0..num_octets {
        len = len
            .checked_mul(256)?
            .checked_add(data[content_pos + offset] as usize)?;
    }
    if len < 0x80 {
        return None;
    }
    Some((len, hdr_end))
}

/// Read one DER tag-length-value triple returning `(tag, value_start, next_pos)`.
fn read_der_tlv(data: &[u8], pos: usize) -> Option<(u8, usize, usize)> {
    let tag = *data.get(pos)?;
    if (tag & 0x1F) == 0x1F {
        return None;
    }
    let (len, value_start) = read_der_len(data, pos.checked_add(1)?)?;
    let value_end = value_start.checked_add(len)?;
    if value_end > data.len() {
        return None;
    }
    Some((tag, value_start, value_end))
}

/// Match a DNS pattern (supporting single-label wildcard `*.`) against `host`.
pub fn match_dns_pattern(pattern: &str, host: &str) -> bool {
    if pattern.is_empty() || host.is_empty() || host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    if pattern.eq_ignore_ascii_case(host) {
        return true;
    }
    if let Some(suffix) = pattern.strip_prefix("*.") {
        if suffix.is_empty() || suffix.contains('*') || !suffix.contains('.') {
            return false;
        }
        if let Some(dot_idx) = host.find('.') {
            if dot_idx == 0 {
                return false;
            }
            let tail = &host[dot_idx + 1..];
            return !tail.is_empty() && tail.eq_ignore_ascii_case(suffix);
        }
    }
    false
}

/// Parse a dotted IPv4 literal into 4 octets.
fn parse_ipv4_octets(name: &str) -> Option<[u8; 4]> {
    let mut out = [0u8; 4];
    let mut part = 0usize;
    let mut val = 0u16;
    let mut digits = 0usize;
    for b in name.bytes() {
        if b == b'.' {
            if digits == 0 || part >= 3 {
                return None;
            }
            out[part] = val as u8;
            part += 1;
            val = 0;
            digits = 0;
        } else if b.is_ascii_digit() {
            val = val * 10 + (b - b'0') as u16;
            if val > 255 {
                return None;
            }
            digits += 1;
        } else {
            return None;
        }
    }
    if part == 3 && digits > 0 {
        out[3] = val as u8;
        Some(out)
    } else {
        None
    }
}

/// Check whether `name` parses as a dotted IPv4 literal.
pub fn is_ipv4_literal(name: &str) -> bool {
    parse_ipv4_octets(name).is_some()
}

/// Extract the first CN string from a DER-encoded X.509 `Name`.
fn extract_common_name(
    der: &[u8],
    name_value_start: usize,
    name_end: usize,
    cn_out: &mut [u8; 128],
    cn_len_out: &mut usize,
) -> Result<(), &'static str> {
    let mut rdn_pos = name_value_start;
    while rdn_pos < name_end {
        let (rdn_tag, rdn_start, rdn_end) =
            read_der_tlv(der, rdn_pos).ok_or("TLS 1.3 malformed X.509 subject RDN")?;
        if rdn_tag != TAG_SET || rdn_end > name_end {
            return Err("TLS 1.3 invalid X.509 subject RDN tag");
        }

        let mut atv_pos = rdn_start;
        while atv_pos < rdn_end {
            let (atv_tag, atv_start, atv_end) =
                read_der_tlv(der, atv_pos).ok_or("TLS 1.3 malformed X.509 attribute")?;
            if atv_tag != TAG_SEQUENCE || atv_end > rdn_end {
                return Err("TLS 1.3 invalid X.509 attribute sequence");
            }

            let (oid_tag, oid_start, oid_end) =
                read_der_tlv(der, atv_start).ok_or("TLS 1.3 malformed X.509 attribute OID")?;
            if oid_tag != TAG_OID || oid_end > atv_end {
                return Err("TLS 1.3 invalid X.509 attribute OID");
            }

            let (value_tag, value_start, value_end) =
                read_der_tlv(der, oid_end).ok_or("TLS 1.3 malformed X.509 attribute value")?;
            if value_end > atv_end {
                return Err("TLS 1.3 invalid X.509 attribute value bounds");
            }

            let is_string = matches!(
                value_tag,
                TAG_UTF8_STRING | TAG_PRINTABLE_STRING | TAG_IA5_STRING | TAG_TELETEX_STRING
            );
            if der[oid_start..oid_end] == OID_COMMON_NAME && is_string && *cn_len_out == 0 {
                if let Ok(cn) = core::str::from_utf8(&der[value_start..value_end]) {
                    let copy_len = cn.len().min(cn_out.len());
                    cn_out[..copy_len].copy_from_slice(&cn.as_bytes()[..copy_len]);
                    *cn_len_out = copy_len;
                }
            }
            atv_pos = atv_end;
        }
        rdn_pos = rdn_end;
    }
    Ok(())
}

/// Hostname/SAN matching accumulator used while parsing X.509 extensions.
struct SanMatch<'a> {
    expected_host: &'a str,
    expected_ip: Option<[u8; 4]>,
    cn_out: &'a mut [u8; 128],
    cn_len_out: &'a mut usize,
    first_name_saved: bool,
    san_present: bool,
    san_matched: bool,
}

/// Extract SAN names from a DER-encoded `Extensions` sequence.
fn extract_subject_alt_names(
    der: &[u8],
    extensions_tag: u8,
    ext_start: usize,
    ext_end: usize,
    san: &mut SanMatch<'_>,
) -> Result<(), &'static str> {
    if extensions_tag != TAG_CONTEXT_3 {
        return Err("TLS 1.3 invalid X.509 extensions tag");
    }

    let (ext_seq_tag, ext_seq_start, ext_seq_end) =
        read_der_tlv(der, ext_start).ok_or("TLS 1.3 malformed X.509 extensions sequence")?;
    if ext_seq_tag != TAG_SEQUENCE || ext_seq_end != ext_end {
        return Err("TLS 1.3 invalid X.509 extensions wrapper");
    }

    let mut pos = ext_seq_start;
    while pos < ext_seq_end {
        let (ext_tag, sequence_start, sequence_end) =
            read_der_tlv(der, pos).ok_or("TLS 1.3 malformed X.509 extension")?;
        if ext_tag != TAG_SEQUENCE || sequence_end > ext_seq_end {
            return Err("TLS 1.3 invalid X.509 extension tag");
        }

        let (oid_tag, oid_start, oid_end) =
            read_der_tlv(der, sequence_start).ok_or("TLS 1.3 malformed X.509 extension OID")?;
        if oid_tag != TAG_OID || oid_end > sequence_end {
            return Err("TLS 1.3 invalid X.509 extension OID");
        }

        let (mut value_tag, mut value_start, mut value_end) =
            read_der_tlv(der, oid_end).ok_or("TLS 1.3 missing X.509 extension value")?;
        if value_tag == TAG_BOOLEAN {
            if value_end - value_start != 1 || !matches!(der[value_start], 0x00 | 0xFF) {
                return Err("TLS 1.3 invalid X.509 extension critical flag");
            }
            (value_tag, value_start, value_end) = read_der_tlv(der, value_end)
                .ok_or("TLS 1.3 missing X.509 extension value after critical")?;
        }
        if value_tag != TAG_OCTET_STRING || value_end > sequence_end {
            return Err("TLS 1.3 invalid X.509 extension value");
        }

        if der[oid_start..oid_end] == OID_SUBJECT_ALT_NAME {
            let (gn_seq_tag, gn_start, gn_end) =
                read_der_tlv(der, value_start).ok_or("TLS 1.3 malformed GeneralNames sequence")?;
            if gn_seq_tag != TAG_SEQUENCE || gn_end != value_end {
                return Err("TLS 1.3 invalid GeneralNames sequence");
            }
            san.san_present = true;

            let mut gn_pos = gn_start;
            while gn_pos < gn_end {
                let (gn_tag, gn_val_start, gn_val_end) =
                    read_der_tlv(der, gn_pos).ok_or("TLS 1.3 malformed GeneralName entry")?;
                if gn_val_end > gn_end {
                    return Err("TLS 1.3 invalid GeneralName bounds");
                }
                if gn_tag == TAG_DNS_NAME {
                    if let Ok(dns_name) = core::str::from_utf8(&der[gn_val_start..gn_val_end]) {
                        if !san.first_name_saved {
                            let copy_len = dns_name.len().min(san.cn_out.len());
                            san.cn_out[..copy_len]
                                .copy_from_slice(&dns_name.as_bytes()[..copy_len]);
                            *san.cn_len_out = copy_len;
                            san.first_name_saved = true;
                        }
                        if match_dns_pattern(dns_name, san.expected_host) {
                            san.san_matched = true;
                        }
                    }
                } else if gn_tag == TAG_IP_ADDRESS && gn_val_end - gn_val_start == 4 {
                    if let Some(expected_ip) = san.expected_ip {
                        if der[gn_val_start..gn_val_end] == expected_ip {
                            san.san_matched = true;
                        }
                    }
                }
                gn_pos = gn_val_end;
            }
        }
        pos = sequence_end;
    }
    Ok(())
}

/// Parse TLS 1.3 `Certificate` body, extract primary CN/SAN and verify hostname if required.
pub fn verify_certificate_payload(
    cert_msg_body: &[u8],
    expected_host: &str,
    allow_insecure: bool,
    cn_out: &mut [u8; 128],
    cn_len_out: &mut usize,
) -> Result<(), &'static str> {
    if cert_msg_body.len() < 4 {
        return Err("TLS 1.3 Certificate payload truncated");
    }
    let ctx_len = cert_msg_body[0] as usize;
    let list_start = 1usize
        .checked_add(ctx_len)
        .ok_or("TLS 1.3 Certificate context overflow")?;
    if list_start
        .checked_add(3)
        .is_none_or(|e| e > cert_msg_body.len())
    {
        return Err("TLS 1.3 Certificate list header truncated");
    }
    let list_len = ((cert_msg_body[list_start] as usize) << 16)
        | ((cert_msg_body[list_start + 1] as usize) << 8)
        | (cert_msg_body[list_start + 2] as usize);
    let entries_start = list_start + 3;
    if list_len < 4
        || entries_start
            .checked_add(list_len)
            .is_none_or(|e| e > cert_msg_body.len())
    {
        return Err("TLS 1.3 empty or malformed certificate chain");
    }

    let entry_len = ((cert_msg_body[entries_start] as usize) << 16)
        | ((cert_msg_body[entries_start + 1] as usize) << 8)
        | (cert_msg_body[entries_start + 2] as usize);
    let cert_start = entries_start + 3;
    let cert_end = cert_start
        .checked_add(entry_len)
        .ok_or("TLS 1.3 Certificate entry length overflow")?;
    if entry_len < 16 || cert_end > cert_msg_body.len() {
        return Err("TLS 1.3 malformed leaf X.509 certificate");
    }
    let leaf_der = &cert_msg_body[cert_start..cert_end];

    let (cert_tag, cert_seq_start, cert_seq_end) =
        read_der_tlv(leaf_der, 0).ok_or("TLS 1.3 malformed X.509 DER sequence")?;
    if cert_tag != TAG_SEQUENCE || cert_seq_end != leaf_der.len() {
        return Err("TLS 1.3 invalid X.509 DER sequence");
    }

    let (tbs_tag, tbs_start, tbs_end) =
        read_der_tlv(leaf_der, cert_seq_start).ok_or("TLS 1.3 missing X.509 TBSCertificate")?;
    if tbs_tag != TAG_SEQUENCE || tbs_end > cert_seq_end {
        return Err("TLS 1.3 invalid X.509 TBSCertificate");
    }

    let mut pos = tbs_start;
    if pos < tbs_end && leaf_der[pos] == TAG_CONTEXT_0 {
        let (_, _, next) = read_der_tlv(leaf_der, pos).ok_or("TLS 1.3 malformed X.509 version")?;
        pos = next;
    }

    // serialNumber, signature, issuer, validity
    for expected_tag in [TAG_INTEGER, TAG_SEQUENCE, TAG_SEQUENCE, TAG_SEQUENCE] {
        if pos >= tbs_end {
            return Err("TLS 1.3 truncated X.509 TBSCertificate");
        }
        let (tag, _, next) =
            read_der_tlv(leaf_der, pos).ok_or("TLS 1.3 malformed X.509 TBSCertificate field")?;
        if tag != expected_tag || next > tbs_end {
            return Err("TLS 1.3 unexpected X.509 TBSCertificate field");
        }
        pos = next;
    }

    // subject
    if pos >= tbs_end {
        return Err("TLS 1.3 missing X.509 subject");
    }
    let (subject_tag, subject_start, subject_end) =
        read_der_tlv(leaf_der, pos).ok_or("TLS 1.3 malformed X.509 subject")?;
    if subject_tag != TAG_SEQUENCE || subject_end > tbs_end {
        return Err("TLS 1.3 invalid X.509 subject");
    }
    let mut subject_pos = subject_end;

    // subjectPublicKeyInfo
    if subject_pos >= tbs_end {
        return Err("TLS 1.3 missing X.509 SubjectPublicKeyInfo");
    }
    let (spki_tag, _, spki_end) = read_der_tlv(leaf_der, subject_pos)
        .ok_or("TLS 1.3 malformed X.509 SubjectPublicKeyInfo")?;
    if spki_tag != TAG_SEQUENCE || spki_end > tbs_end {
        return Err("TLS 1.3 invalid X.509 SubjectPublicKeyInfo");
    }
    subject_pos = spki_end;

    let mut extensions: Option<(u8, usize, usize)> = None;
    while subject_pos < tbs_end {
        let (tag, value_start, next) =
            read_der_tlv(leaf_der, subject_pos).ok_or("TLS 1.3 malformed X.509 optional field")?;
        if next > tbs_end {
            return Err("TLS 1.3 invalid X.509 optional field bounds");
        }
        if tag == TAG_CONTEXT_3 {
            if extensions.is_some() {
                return Err("TLS 1.3 duplicate X.509 extensions");
            }
            extensions = Some((tag, value_start, next));
        }
        subject_pos = next;
    }

    *cn_len_out = 0;
    extract_common_name(leaf_der, subject_start, subject_end, cn_out, cn_len_out)?;
    let cn_name_len = *cn_len_out;
    let target_ip = parse_ipv4_octets(expected_host);
    let mut san = SanMatch {
        expected_host,
        expected_ip: target_ip,
        cn_out,
        cn_len_out,
        first_name_saved: false,
        san_present: false,
        san_matched: false,
    };

    if let Some((tag, start, end)) = extensions {
        extract_subject_alt_names(leaf_der, tag, start, end, &mut san)?;
    }

    // RFC 6125: once a SAN is present it is authoritative; CN is only a legacy fallback.
    if !san.san_present && cn_name_len > 0 {
        let cn = core::str::from_utf8(&san.cn_out[..cn_name_len]).unwrap_or("");
        san.san_matched = match_dns_pattern(cn, expected_host)
            || target_ip.is_some_and(|ip| parse_ipv4_octets(cn) == Some(ip));
    }

    if !allow_insecure && !expected_host.is_empty() && !san.san_matched {
        return Err("TLS 1.3 certificate SAN/CN does not match target host");
    }

    Ok(())
}
