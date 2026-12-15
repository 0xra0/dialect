// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure helpers shared by every loader: extension tables, text detection,
//! chunk splitting, output filenames, and the whitespace-preserving segment
//! rule from `_preserving_segment`.

use std::path::Path;

use crate::{Slot, TextSegment};

pub const TEXT_EXTENSIONS: &[&str] = &[
    ".txt", ".text", ".md", ".markdown", ".mdown", ".rst", ".log", ".nfo", ".readme", ".tex", ".org", ".adoc",
];
pub const KV_EXTENSIONS: &[&str] = &[
    ".ini", ".cfg", ".conf", ".properties", ".desktop", ".toml", ".yaml", ".yml", ".env",
];
pub const HTML_EXTENSIONS: &[&str] = &[".html", ".htm", ".xhtml"];
pub const SUBTITLE_EXTENSIONS: &[&str] = &[".srt", ".vtt", ".ass", ".ssa"];

/// `supported_extensions()`: sorted union, including the fixed extras.
pub fn supported_extensions() -> Vec<&'static str> {
    let mut all: Vec<&'static str> = Vec::new();
    all.extend_from_slice(TEXT_EXTENSIONS);
    all.extend_from_slice(KV_EXTENSIONS);
    all.extend_from_slice(HTML_EXTENSIONS);
    all.extend_from_slice(SUBTITLE_EXTENSIONS);
    all.extend_from_slice(&[".json", ".csv", ".tsv", ".xml", ".docx", ".odt", ".epub"]);
    all.sort_unstable();
    all.dedup();
    all
}

/// `is_translatable_text`: skip punctuation, whitespace and numeric data.
pub fn is_translatable_text(text: &str) -> bool {
    !text.is_empty() && text.chars().any(char::is_alphabetic)
}

/// Split `raw` into leading whitespace, core, and trailing whitespace,
/// mirroring `re.match(r"^(\s*)(.*?)(\s*)$", raw, re.DOTALL)`.
///
/// Returns `None` when either the whole string or the core is untranslatable.
pub fn split_preserving(raw: &str) -> Option<(&str, &str, &str)> {
    if !is_translatable_text(raw) {
        return None;
    }
    let trimmed_start = raw.trim_start();
    let prefix_len = raw.len() - trimmed_start.len();
    let core = raw.trim();
    if !is_translatable_text(core) {
        return None;
    }
    let suffix_start = prefix_len + core.len();
    Some((&raw[..prefix_len], core, &raw[suffix_start..]))
}

/// Build a segment for `raw` writing to `slot`, or `None` if untranslatable.
pub fn make_segment(raw: &str, slot: Slot) -> Option<TextSegment> {
    let (prefix, core, suffix) = split_preserving(raw)?;
    Some(TextSegment {
        text: core.to_string(),
        prefix: prefix.to_string(),
        suffix: suffix.to_string(),
        slot,
    })
}

/// Python `str.splitlines(keepends=True)`.
///
/// Splits after `\n`, `\r`, `\r\n`, and the Unicode line boundaries Python
/// honours, keeping the terminator on each line.
pub fn split_lines_keepends(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        current.push(ch);
        match ch {
            '\n' => {
                out.push(std::mem::take(&mut current));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    current.push(chars.next().expect("peeked"));
                }
                out.push(std::mem::take(&mut current));
            }
            '\u{0b}' | '\u{0c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                out.push(std::mem::take(&mut current));
            }
            _ => {}
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// `translated_filename`.
pub fn translated_filename(source: &Path, dest_lang: &str) -> String {
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // Python's `Path.suffix` is empty both for "weird." and for dotfiles,
    // where Rust's `extension()` can report an empty or dot-prefixed name.
    // Treat an empty extension as "no suffix" so both agree.
    match source.extension().filter(|ext| !ext.is_empty()) {
        Some(ext) => {
            let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            format!("{stem}.{dest_lang}.{}", ext.to_string_lossy())
        }
        None => format!("{name}.{dest_lang}"),
    }
}

/// `split_for_translation`, returning `(body, separator_after_body)` pairs.
///
/// Python slices by character; every pattern it searches for is ASCII, so
/// searching the equivalent character window gives the same cut points.
pub fn split_for_translation(text: &str, max_chars: usize) -> Vec<(String, String)> {
    if max_chars == 0 || text.chars().count() <= max_chars {
        return vec![(text.to_string(), String::new())];
    }

    let mut result = Vec::new();
    let mut remaining = text;

    while remaining.chars().count() > max_chars {
        let window: String = remaining.chars().take(max_chars).collect();
        let half_offset: usize = window
            .char_indices()
            .nth(max_chars / 2)
            .map(|(i, _)| i)
            .unwrap_or(window.len());

        let mut best: Option<(usize, usize)> = None;
        for pattern in ["\n\n", "\r\n\r\n", "\n", ". ", "! ", "? ", "; ", ", ", " "] {
            if let Some(rel) = window[half_offset..].rfind(pattern) {
                let pos = half_offset + rel;
                if best.map(|(p, _)| pos > p).unwrap_or(true) {
                    best = Some((pos, pattern.len()));
                }
            }
        }

        let (body, separator) = match best {
            Some((pos, sep_len)) => {
                let matched = &window[pos..pos + sep_len];
                // Python: keep the separator out of the body unless it is
                // entirely whitespace (the "\n\n" and "\n" cases).
                let body_end = pos + if matched.chars().all(char::is_whitespace) { 0 } else { sep_len - 1 };
                let after = &remaining[body_end..];
                let sep_end = after.find(|c: char| !c.is_whitespace()).unwrap_or(after.len());
                let sep = &after[..sep_end];
                let separator = if sep.is_empty() { " ".to_string() } else { sep.to_string() };
                if body_end == 0 {
                    break;
                }
                (remaining[..body_end].to_string(), separator)
            }
            None => {
                let body: String = remaining.chars().take(max_chars).collect();
                (body, String::new())
            }
        };

        let consumed = body.len() + separator.len();
        result.push((body, separator));
        remaining = &remaining[consumed..];
    }

    if !remaining.is_empty() {
        result.push((remaining.to_string(), String::new()));
    }
    result
}
