// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/documents.py`.
//!
//! The Python module hands each translatable string a closure that writes the
//! translated value back into the parsed document. Closures borrowing the same
//! document cannot coexist in Rust, so the port stores what the closure would
//! have captured — the slot to write to plus the whitespace prefix/suffix to
//! re-attach — as plain data. The observable behaviour is the same: `segments`
//! exposes only translatable core text, and applying a translation restores
//! the original surrounding whitespace.

pub mod csv_doc;
pub mod encoding;
pub mod error;
pub mod json_doc;
pub mod keyvalue;
pub mod markup;
pub mod office;
pub mod plain;
pub mod subtitles;
pub mod text;

pub use error::{DocumentError, InvalidDocumentError, UnsupportedDocumentError};

use std::path::{Path, PathBuf};

pub use text::{is_translatable_text, split_for_translation, supported_extensions, translated_filename};

/// Where a segment's translation goes once the document is written back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
    /// Index into a `Vec<String>` of pieces (plain text, lines, CSV cells).
    Index(usize),
    /// Row and column of a CSV/TSV table.
    Cell(usize, usize),
    /// One or more line indexes replaced together (subtitle cue text).
    Lines(Vec<usize>),
    /// JSON path from the root. Empty path is not used (scalars only).
    Json(Vec<JsonKey>),
    /// XML/HTML element path, identifying text or tail.
    Xml { path: Vec<usize>, part: XmlPart },
    /// Office document part plus the text slots of one paragraph.
    Office { part: String, nodes: Vec<OfficeNode> },
    /// EPUB page index plus the ordinal of a translatable text node on it.
    Epub { page: usize, ordinal: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonKey {
    Key(String),
    Index(usize),
}

/// One writable text position inside an office-document paragraph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfficeNode {
    /// Element-index path from the part root.
    pub path: Vec<usize>,
    pub kind: XmlPart,
    /// Length of the original text at this position, used to redistribute a
    /// translation proportionally (as `_distribute_translation` does).
    pub len: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmlPart {
    Text,
    Tail,
}

/// A translatable piece of a structured document.
#[derive(Debug, Clone)]
pub struct TextSegment {
    /// The text sent to the translator, without surrounding whitespace.
    pub text: String,
    pub(crate) prefix: String,
    pub(crate) suffix: String,
    pub(crate) slot: Slot,
}

impl TextSegment {
    /// Build a segment explicitly. The loaders use this internally; exposing
    /// it also lets callers construct fixtures for differential tests.
    pub fn new(
        text: impl Into<String>,
        prefix: impl Into<String>,
        suffix: impl Into<String>,
        slot: Slot,
    ) -> Self {
        Self {
            text: text.into(),
            prefix: prefix.into(),
            suffix: suffix.into(),
            slot,
        }
    }

    /// Rebuild the value to store for a translation of `value`.
    pub(crate) fn decorate(&self, value: &str) -> String {
        format!("{}{}{}", self.prefix, value, self.suffix)
    }
}

/// Parsed document with translatable segments and a same-format writer.
pub struct StructuredDocument {
    pub source: PathBuf,
    pub format_name: String,
    pub segments: Vec<TextSegment>,
    backing: Box<dyn Backing>,
}

impl StructuredDocument {
    pub fn new(source: PathBuf, format_name: impl Into<String>, segments: Vec<TextSegment>, backing: Box<dyn Backing>) -> Self {
        Self {
            source,
            format_name: format_name.into(),
            segments,
            backing,
        }
    }

    /// Apply one translation to its slot. `index` refers to `self.segments`.
    pub fn apply(&mut self, index: usize, translation: &str) {
        let Some(segment) = self.segments.get(index) else { return };
        let decorated = segment.decorate(translation);
        let slot = segment.slot.clone();
        self.backing.apply(&slot, &decorated);
    }

    pub fn apply_all<'a>(&mut self, translations: impl Iterator<Item = &'a String>) {
        for (index, value) in translations.enumerate() {
            if index < self.segments.len() {
                self.apply(index, value);
            }
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), DocumentError> {
        self.backing.save(path)
    }
}

/// Mutable parsed representation of one document format.
pub trait Backing {
    fn apply(&mut self, slot: &Slot, value: &str);
    fn save(&self, path: &Path) -> Result<(), DocumentError>;
}

/// `load_document` with a UTF-text fallback for unknown extensions.
pub fn load_document(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let suffix = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
        .unwrap_or_default();

    match suffix.as_str() {
        ".docx" => office::docx(path),
        ".odt" => office::odt(path),
        ".epub" => office::epub(path),
        ".json" => json_doc::load(path),
        ".csv" => csv_doc::load(path, ','),
        ".tsv" => csv_doc::load(path, '\t'),
        s if subtitles::is_subtitle_extension(s) => subtitles::load(path),
        s if markup::is_html_extension(s) => markup::html(path),
        ".xml" => markup::xml(path),
        s if keyvalue::is_key_value_extension(s) => keyvalue::load(path),
        _ => plain::load(path),
    }
}
