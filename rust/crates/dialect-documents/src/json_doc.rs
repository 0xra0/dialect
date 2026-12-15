// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! `_json_document`: walk every string value and translate it in place,
//! preserving the source's indentation style where it can be detected.

use std::path::Path;

use crate::plain::read_text;
use crate::text::{is_translatable_text, make_segment};
use crate::{Backing, DocumentError, JsonKey, Slot, StructuredDocument};

pub fn load(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let (text, _encoding) = read_text(path)?;
    let data: serde_json::Value = serde_json::from_str(&text)
        .map_err(|e| DocumentError::invalid(format!("Invalid JSON: {e}")))?;

    let mut segments = Vec::new();
    walk(&data, &mut Vec::new(), &mut segments);

    // `re.search(r"\n([ \t]+)[\"}]", text)` → tab if tabs present, else width.
    let style = indent_style(&text);
    let compact = !text.contains('\n');
    let trailing_newline = text.ends_with('\n');

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        "JSON",
        segments,
        Box::new(JsonBacking { data, style, compact, trailing_newline }),
    ))
}

fn walk(value: &serde_json::Value, path: &mut Vec<JsonKey>, segments: &mut Vec<crate::TextSegment>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                path.push(JsonKey::Key(key.clone()));
                walk(child, path, segments);
                path.pop();
            }
        }
        serde_json::Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                path.push(JsonKey::Index(index));
                walk(child, path, segments);
                path.pop();
            }
        }
        serde_json::Value::String(s) if is_translatable_text(s) => {
            if let Some(segment) = make_segment(s, Slot::Json(path.clone())) {
                segments.push(segment);
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone, Copy)]
enum IndentStyle {
    Spaces(usize),
    Tabs,
}

fn indent_style(text: &str) -> IndentStyle {
    // Find the first newline followed by whitespace and then `"` or `}`.
    for (offset, _) in text.match_indices('\n') {
        let rest = &text[offset + 1..];
        let ws_len = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        if ws_len == 0 {
            continue;
        }
        let whitespace = &rest[..ws_len];
        if rest[ws_len..].starts_with(['"', '}']) {
            return if whitespace.contains('\t') {
                IndentStyle::Tabs
            } else {
                IndentStyle::Spaces(ws_len)
            };
        }
    }
    IndentStyle::Spaces(2)
}

struct JsonBacking {
    data: serde_json::Value,
    style: IndentStyle,
    compact: bool,
    trailing_newline: bool,
}

impl Backing for JsonBacking {
    fn apply(&mut self, slot: &Slot, value: &str) {
        let Slot::Json(path) = slot else { return };
        let mut cursor = &mut self.data;
        for key in path {
            match (key, cursor) {
                (JsonKey::Key(k), serde_json::Value::Object(map)) => {
                    let Some(next) = map.get_mut(k) else { return };
                    cursor = next;
                }
                (JsonKey::Index(i), serde_json::Value::Array(items)) => {
                    let Some(next) = items.get_mut(*i) else { return };
                    cursor = next;
                }
                _ => return,
            }
        }
        *cursor = serde_json::Value::String(value.to_string());
    }

    fn save(&self, path: &Path) -> Result<(), DocumentError> {
        let mut rendered = if self.compact {
            serde_json::to_string(&self.data).map_err(|e| DocumentError::invalid(e.to_string()))?
        } else {
            let indent = match self.style {
                IndentStyle::Tabs => b"\t".to_vec(),
                IndentStyle::Spaces(n) => vec![b' '; n],
            };
            let formatter = serde_json::ser::PrettyFormatter::with_indent(&indent);
            let mut bytes = Vec::new();
            let mut ser = serde_json::Serializer::with_formatter(&mut bytes, formatter);
            serde::Serialize::serialize(&self.data, &mut ser)
                .map_err(|e| DocumentError::invalid(e.to_string()))?;
            String::from_utf8(bytes).map_err(|e| DocumentError::invalid(e.to_string()))?
        };
        if self.trailing_newline {
            rendered.push('\n');
        }
        std::fs::write(path, rendered)?;
        Ok(())
    }
}
