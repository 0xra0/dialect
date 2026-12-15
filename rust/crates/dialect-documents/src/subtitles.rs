// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! `_subtitle_document` for SRT, WebVTT, ASS and SSA.
//!
//! SRT and VTT translate the text lines after a `-->` timing line inside each
//! cue block. ASS/SSA translate the dialogue text, i.e. the last field of a
//! `Dialogue:` line inside `[Events]`.

use std::path::Path;

use crate::plain::read_text;
use crate::text::{make_segment, split_lines_keepends};
use crate::{Backing, DocumentError, Slot, StructuredDocument};

pub fn is_subtitle_extension(suffix: &str) -> bool {
    matches!(suffix, ".srt" | ".vtt" | ".ass" | ".ssa")
}

pub fn load(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let (text, _encoding) = read_text(path)?;
    let suffix = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let lines = split_lines_keepends(&text);
    let mut segments = Vec::new();

    if suffix == "ass" || suffix == "ssa" {
        ass_segments(&lines, &mut segments);
    } else {
        cue_segments(&lines, &mut segments);
    }

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        suffix.to_uppercase(),
        segments,
        Box::new(SubtitleBacking { lines }),
    ))
}

fn ass_segments(lines: &[String], segments: &mut Vec<crate::TextSegment>) {
    let mut field_count = 10usize;
    let mut in_events = false;

    for (index, line) in lines.iter().enumerate() {
        let stripped = line.trim();
        let lower = stripped.to_lowercase();

        if lower == "[events]" {
            in_events = true;
            continue;
        }
        if stripped.starts_with('[') && stripped.ends_with(']') && lower != "[events]" {
            in_events = false;
            continue;
        }
        if !in_events {
            continue;
        }
        if lower.starts_with("format:") {
            let fields = stripped.split_once(':').map(|(_, rest)| rest).unwrap_or("").split(',').count();
            field_count = fields.max(1);
            continue;
        }
        if !lower.starts_with("dialogue:") {
            continue;
        }

        let body = line[..line.len() - line.trim_end_matches(['\r', '\n']).len()].len();
        let body = &line["Dialogue:".len()..body];
        let parts: Vec<&str> = body.splitn(field_count, ',').collect();
        if parts.len() < field_count {
            continue;
        }
        let dialogue = parts[parts.len() - 1];

        if let Some(segment) = make_segment(dialogue, Slot::Lines(vec![index])) {
            segments.push(segment);
        }
    }
}

fn cue_segments(lines: &[String], segments: &mut Vec<crate::TextSegment>) {
    // Blocks are runs of non-blank lines; a trailing empty line closes a block.
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    for index in 0..=lines.len() {
        let is_blank = index == lines.len() || lines[index].trim().is_empty();
        if is_blank {
            if index > start {
                blocks.push((start, index));
            }
            start = index + 1;
        }
    }

    for (start, end) in blocks {
        let timing = (start..end).find(|i| lines[*i].contains("-->"));
        let Some(timing_index) = timing else { continue };
        if timing_index + 1 >= end {
            continue;
        }

        let text_indexes: Vec<usize> = (timing_index + 1..end).collect();
        let raw: String = text_indexes.iter().map(|i| lines[*i].as_str()).collect();

        if let Some(segment) = make_segment(&raw, Slot::Lines(text_indexes)) {
            segments.push(segment);
        }
    }
}

struct SubtitleBacking {
    lines: Vec<String>,
}

impl Backing for SubtitleBacking {
    fn apply(&mut self, slot: &Slot, value: &str) {
        let Slot::Lines(indexes) = slot else { return };
        let Some(&first) = indexes.first() else { return };

        // Preserve the line ending of the last original line, as the Python
        // setter does.
        let trailing = self
            .lines
            .get(*indexes.last().unwrap_or(&first))
            .map(|l| {
                if l.ends_with("\r\n") {
                    "\r\n"
                } else if l.ends_with('\n') {
                    "\n"
                } else {
                    ""
                }
            })
            .unwrap_or("");

        let body = value.trim_end_matches(['\r', '\n']);
        if let Some(line) = self.lines.get_mut(first) {
            *line = format!("{body}{trailing}");
        }
        for extra in indexes.iter().skip(1) {
            if let Some(line) = self.lines.get_mut(*extra) {
                line.clear();
            }
        }
    }

    fn save(&self, path: &Path) -> Result<(), DocumentError> {
        std::fs::write(path, self.lines.concat())?;
        Ok(())
    }
}
