// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! `_key_value_document` for INI/TOML/YAML/properties-style files.
//!
//! Only human-readable values are translated: comments, section headers,
//! booleans/nulls, URLs, paths and interpolation references are skipped.

use std::path::Path;

use fancy_regex::Regex;

use crate::plain::read_text;
use crate::text::{is_translatable_text, split_lines_keepends};
use crate::{Backing, DocumentError, Slot, StructuredDocument};

pub fn is_key_value_extension(suffix: &str) -> bool {
    crate::text::KV_EXTENSIONS.contains(&suffix)
}

const SKIPPED_LITERALS: &[&str] = &["true", "false", "null", "none", "yes", "no", "on", "off"];

pub fn load(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let (text, _encoding) = read_text(path)?;
    let lines = split_lines_keepends(&text);
    let mut segments = Vec::new();

    let key_value = Regex::new(r"^(\s*(?:[-]\s+)?(?:[^:=\n]+?)\s*[:=]\s*)(.*)$").expect("valid regex");
    let list_item = Regex::new(r"^(\s*-\s+)(.*)$").expect("valid regex");

    for (index, line) in lines.iter().enumerate() {
        let body = line.trim_end_matches(['\r', '\n']);
        let stripped = body.trim_start();

        if stripped.is_empty()
            || stripped.starts_with('#')
            || stripped.starts_with(';')
            || stripped.starts_with("//")
            || stripped.starts_with('[')
        {
            continue;
        }

        let captures = key_value
            .captures(body)
            .ok()
            .flatten()
            .or_else(|| list_item.captures(body).ok().flatten());
        let Some(captures) = captures else { continue };

        let prefix = captures.get(1).map(|m| m.as_str()).unwrap_or_default();
        let value = captures.get(2).map(|m| m.as_str()).unwrap_or_default().trim();

        if !is_translatable_text(value) {
            continue;
        }
        if SKIPPED_LITERALS.contains(&value.to_lowercase().as_str()) {
            continue;
        }
        if value.contains("://")
            || value.starts_with('/')
            || value.starts_with("./")
            || value.starts_with("../")
            || value.starts_with("${")
            || value.starts_with('$')
            || value.starts_with('~')
        {
            continue;
        }

        let (quote, inner) = if value.len() >= 2 {
            let first = value.chars().next().unwrap_or(' ');
            let last = value.chars().last().unwrap_or(' ');
            if first == last && (first == '"' || first == '\'') {
                (Some(first), &value[first.len_utf8()..value.len() - last.len_utf8()])
            } else {
                (None, value)
            }
        } else {
            (None, value)
        };

        if !is_translatable_text(inner) {
            continue;
        }

        let mut segment = match crate::text::make_segment(inner, Slot::Index(index)) {
            Some(segment) => segment,
            None => continue,
        };

        // The slot stores the full replacement line, so carry the prefix and
        // quote characters here rather than in a closure.
        let quote_char = quote.map(String::from).unwrap_or_default();
        segment.prefix = format!("{prefix}{quote_char}{}", segment.prefix);
        segment.suffix = format!("{}{quote_char}", segment.suffix);
        segments.push(segment);
    }

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        "Structured text",
        segments,
        Box::new(KeyValueBacking { lines }),
    ))
}

struct KeyValueBacking {
    lines: Vec<String>,
}

impl Backing for KeyValueBacking {
    fn apply(&mut self, slot: &Slot, value: &str) {
        if let Slot::Index(index) = slot {
            if let Some(line) = self.lines.get_mut(*index) {
                // Preserve the original line terminator.
                let ending = line[line.trim_end_matches(['\r', '\n']).len()..].to_string();
                *line = format!("{}{ending}", value.trim_end_matches(['\r', '\n']));
            }
        }
    }

    fn save(&self, path: &Path) -> Result<(), DocumentError> {
        std::fs::write(path, self.lines.concat())?;
        Ok(())
    }
}
