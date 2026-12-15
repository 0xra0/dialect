// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! BOM-aware text decoding shared by the file loaders and ZIP entries.
//!
//! Mirrors `_read_text` in `documents.py`: binary detection, then UTF-32,
//! UTF-16 and UTF-8 (with BOM variants) in that order.

/// Decode bytes that are already known not to be binary.
pub fn decode(raw: &[u8]) -> Option<(String, &'static str)> {
    if raw.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) || raw.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
        if let Some(text) = decode_utf32(raw) {
            return Some((text, "utf-32"));
        }
    }
    if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        if let Some(text) = decode_utf16(raw) {
            return Some((text, "utf-16"));
        }
    }
    if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return std::str::from_utf8(&raw[3..]).ok().map(|s| (s.to_string(), "utf-8-sig"));
    }
    std::str::from_utf8(raw).ok().map(|s| (s.to_string(), "utf-8"))
}

/// Encode text back into the encoding it was decoded from.
pub fn encode(text: &str, encoding: &str) -> Vec<u8> {
    match encoding {
        "utf-16" => {
            let mut out = vec![0xFF, 0xFE];
            out.extend(text.encode_utf16().flat_map(|u| u.to_le_bytes()));
            out
        }
        "utf-32" => {
            let mut out = vec![0xFF, 0xFE, 0x00, 0x00];
            out.extend(text.chars().flat_map(|c| (c as u32).to_le_bytes()));
            out
        }
        "utf-8-sig" => {
            let mut out = vec![0xEF, 0xBB, 0xBF];
            out.extend(text.as_bytes());
            out
        }
        _ => text.as_bytes().to_vec(),
    }
}

/// True when the bytes look binary (a NUL in the sampled prefix).
pub fn looks_binary(raw: &[u8]) -> bool {
    raw[..raw.len().min(8192)].contains(&0u8)
}

fn decode_utf16(raw: &[u8]) -> Option<String> {
    let body = raw.strip_prefix(&[0xFF, 0xFE]).or_else(|| raw.strip_prefix(&[0xFE, 0xFF]))?;
    if !body.len().is_multiple_of(2) {
        return None;
    }
    let little = raw.starts_with(&[0xFF, 0xFE]);
    let units: Vec<u16> = body
        .as_chunks::<2>().0.iter()
        .map(|c| if little { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
        .collect();
    String::from_utf16(&units).ok()
}

fn decode_utf32(raw: &[u8]) -> Option<String> {
    let (body, little) = if let Some(rest) = raw.strip_prefix(&[0xFF, 0xFE, 0x00, 0x00]) {
        (rest, true)
    } else {
        (raw.strip_prefix(&[0x00, 0x00, 0xFE, 0xFF])?, false)
    };
    if !body.len().is_multiple_of(4) {
        return None;
    }
    let mut out = String::new();
    for c in body.as_chunks::<4>().0 {
        let value = if little {
            u32::from_le_bytes([c[0], c[1], c[2], c[3]])
        } else {
            u32::from_be_bytes([c[0], c[1], c[2], c[3]])
        };
        out.push(char::from_u32(value)?);
    }
    Some(out)
}
