// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! `_csv_document`: translate individual cells, keeping the table shape.

use std::path::Path;

use crate::plain::read_text;
use crate::text::{is_translatable_text, make_segment};
use crate::{Backing, DocumentError, Slot, StructuredDocument};

pub fn load(path: &Path, delimiter: char) -> Result<StructuredDocument, DocumentError> {
    let (text, _encoding) = read_text(path)?;

    // Python uses csv.Sniffer to pick a dialect; when it fails it falls back
    // to the extension's delimiter. Sniffing heuristics differ between
    // implementations, so the port uses the requested delimiter directly and
    // lets the sniffer's job (comma vs tab) come from the extension.
    let rows = parse_rows(&text, delimiter);

    let mut segments = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        for (column_index, value) in row.iter().enumerate() {
            if !is_translatable_text(value) {
                continue;
            }
            if let Some(segment) = make_segment(value, Slot::Cell(row_index, column_index)) {
                segments.push(segment);
            }
        }
    }

    let line_ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let format_name = if delimiter == ',' { "CSV" } else { "TSV" };

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        format_name,
        segments,
        Box::new(CsvBacking { rows, delimiter, line_ending }),
    ))
}

fn parse_rows(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter as u8)
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    reader
        .records()
        .map(|record| record.map(|r| r.iter().map(str::to_string).collect()).unwrap_or_default())
        .collect()
}

struct CsvBacking {
    rows: Vec<Vec<String>>,
    delimiter: char,
    line_ending: &'static str,
}

impl Backing for CsvBacking {
    fn apply(&mut self, slot: &Slot, value: &str) {
        if let Slot::Cell(row, column) = slot {
            if let Some(cell) = self.rows.get_mut(*row).and_then(|r| r.get_mut(*column)) {
                *cell = value.to_string();
            }
        }
    }

    fn save(&self, path: &Path) -> Result<(), DocumentError> {
        let mut writer = csv::WriterBuilder::new()
            .delimiter(self.delimiter as u8)
            .terminator(csv::Terminator::Any(
                if self.line_ending == "\r\n" { b'\r' } else { b'\n' },
            ))
            .quote_style(csv::QuoteStyle::Necessary)
            .from_writer(vec![]);

        for row in &self.rows {
            writer
                .write_record(row)
                .map_err(|e| DocumentError::invalid(e.to_string()))?;
        }
        let bytes = writer.into_inner().map_err(|e| DocumentError::invalid(e.to_string()))?;
        std::fs::write(path, bytes)?;
        Ok(())
    }
}
