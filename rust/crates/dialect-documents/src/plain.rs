// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! `_plain_text_document`: split on blank-line runs so paragraph separators
//! stay outside translatable units.

use std::path::Path;

use crate::text::make_segment;
use crate::{Backing, DocumentError, Slot, StructuredDocument};

pub fn load(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let (text, encoding) = read_text(path)?;
    let pieces = split_paragraph_runs(&text);
    let mut segments = Vec::new();

    for (index, piece) in pieces.iter().enumerate() {
        if let Some(segment) = make_segment(piece, Slot::Index(index)) {
            segments.push(segment);
        }
    }

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        "Text",
        segments,
        Box::new(PlainBacking { pieces, encoding }),
    ))
}

struct PlainBacking {
    pieces: Vec<String>,
    encoding: &'static str,
}

impl Backing for PlainBacking {
    fn apply(&mut self, slot: &Slot, value: &str) {
        if let Slot::Index(index) = slot {
            if let Some(piece) = self.pieces.get_mut(*index) {
                *piece = value.to_string();
            }
        }
    }

    fn save(&self, path: &Path) -> Result<(), DocumentError> {
        write_text(path, &self.pieces.concat(), self.encoding)
    }
}

/// `re.split(r"(\r?\n[\t ]*\r?\n+)", text)` with the separators kept.
///
/// Equivalent to: a `\n` (optionally preceded by `\r`), then spaces/tabs, then
/// one or more `\n` (each optionally preceded by `\r`). Scans in one pass and
/// keeps both the text pieces and the matched separators in order.
fn split_paragraph_runs(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut pieces: Vec<String> = Vec::new();
    let mut piece_start = 0;
    let mut i = 0;

    while i < bytes.len() {
        if let Some((start, end)) = match_paragraph_separator(bytes, i) {
            pieces.push(text[piece_start..start].to_string());
            pieces.push(text[start..end].to_string());
            piece_start = end;
            i = end;
        } else {
            i += 1;
        }
    }

    pieces.push(text[piece_start..].to_string());
    pieces
}

/// Try to match `(\r?\n[\t ]*\r?\n+)` starting at `i`; returns its byte span.
fn match_paragraph_separator(bytes: &[u8], i: usize) -> Option<(usize, usize)> {
    let at_newline = |pos: usize| -> Option<usize> {
        match bytes.get(pos) {
            Some(b'\n') => Some(pos + 1),
            Some(b'\r') if bytes.get(pos + 1) == Some(&b'\n') => Some(pos + 2),
            _ => None,
        }
    };

    let start = i;
    let mut pos = at_newline(i)?;
    while matches!(bytes.get(pos), Some(b'\t') | Some(b' ')) {
        pos += 1;
    }

    // First `\r?\n` of the run's tail is mandatory.
    pos = at_newline(pos)?;
    // Then consume any further `\r?\n` (the trailing `+` in `\n+`).
    while let Some(next) = at_newline(pos) {
        pos = next;
    }
    Some((start, pos))
}

/// `_read_text`: reject binary, then try UTF-8/UTF-16/UTF-32 with BOMs.
pub fn read_text(path: &Path) -> Result<(String, &'static str), DocumentError> {
    let raw = std::fs::read(path)?;
    let head = &raw[..raw.len().min(8192)];
    if head.contains(&0u8) {
        return Err(DocumentError::unsupported(
            "The selected file appears to be binary, not a text document.",
        ));
    }

    let mut encodings: Vec<&'static str> = Vec::new();
    if raw.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) || raw.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
        encodings.push("utf-32");
    }
    if raw.starts_with(&[0xFF, 0xFE]) || raw.starts_with(&[0xFE, 0xFF]) {
        encodings.push("utf-16");
    }
    if raw.starts_with(&[0xEF, 0xBB, 0xBF]) {
        encodings.push("utf-8-sig");
    } else {
        encodings.push("utf-8");
    }

    for encoding in &encodings {
        let decoded = match *encoding {
            "utf-32" => decode_utf32(&raw),
            "utf-16" => decode_utf16(&raw),
            _ => std::str::from_utf8(strip_bom(&raw)).ok().map(|s| s.to_string()),
        };
        if let Some(text) = decoded {
            return Ok((text, encoding));
        }
    }

    Err(DocumentError::unsupported(
        "The selected file is not UTF text. Convert it to UTF-8/UTF-16 before translating.",
    ))
}

fn strip_bom(raw: &[u8]) -> &[u8] {
    raw.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(raw)
}

fn decode_utf16(raw: &[u8]) -> Option<String> {
    if !raw.len().is_multiple_of(2) {
        return None;
    }
    let little = raw.starts_with(&[0xFF, 0xFE]);
    let units: Vec<u16> = raw
        .as_chunks::<2>().0.iter()
        .map(|c| if little { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
        .collect();
    String::from_utf16(&units).ok()
}

fn decode_utf32(raw: &[u8]) -> Option<String> {
    if !raw.len().is_multiple_of(4) {
        return None;
    }
    let little = raw.starts_with(&[0xFF, 0xFE, 0x00, 0x00]);
    let mut out = String::new();
    for c in raw.as_chunks::<4>().0 {
        let value = if little {
            u32::from_le_bytes([c[0], c[1], c[2], c[3]])
        } else {
            u32::from_be_bytes([c[0], c[1], c[2], c[3]])
        };
        out.push(char::from_u32(value)?);
    }
    Some(out)
}

pub fn write_text(path: &Path, text: &str, encoding: &str) -> Result<(), DocumentError> {
    let bytes: Vec<u8> = match encoding {
        "utf-16" => text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect(),
        "utf-32" => text.chars().flat_map(|c| (c as u32).to_le_bytes()).collect(),
        _ => text.as_bytes().to_vec(),
    };
    std::fs::write(path, bytes)?;
    Ok(())
}
