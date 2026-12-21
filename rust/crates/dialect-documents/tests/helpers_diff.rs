// SPDX-License-Identifier: GPL-3.0-or-later
//! Differential check of the pure document helpers against `documents.py`.
//! Fixtures were produced from the original Python implementation before the
//! Python tree was removed.

use dialect_documents::{split_for_translation, supported_extensions, translated_filename};
use std::path::Path;

fn fixture() -> serde_json::Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/helpers.json");
    let raw = std::fs::read_to_string(path).expect("fixture present");
    serde_json::from_str(&raw).expect("fixture json")
}

#[test]
fn split_for_translation_matches_python() {
    let data = fixture();
    let cases = data["splits"].as_array().expect("splits array");
    assert!(cases.len() >= 8, "fixture should cover many shapes");

    for case in cases {
        let text = case["text"].as_str().unwrap();
        let max = case["max"].as_u64().unwrap() as usize;
        let expected: Vec<(String, String)> = case["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p[0].as_str().unwrap().to_string(), p[1].as_str().unwrap().to_string()))
            .collect();

        let actual = split_for_translation(text, max);
        assert_eq!(actual, expected, "split mismatch for max={max}, text={text:?}");
    }
}

#[test]
fn translated_filename_matches_python() {
    let data = fixture();
    for case in data["names"].as_array().unwrap() {
        let path = case["path"].as_str().unwrap();
        let dest = case["dest"].as_str().unwrap();
        let expected = case["out"].as_str().unwrap();
        assert_eq!(
            translated_filename(Path::new(path), dest),
            expected,
            "filename mismatch for {path}"
        );
    }
}

#[test]
fn supported_extensions_match_python() {
    let data = fixture();
    let expected: Vec<String> = data["extensions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    let actual: Vec<String> = supported_extensions().iter().map(|s| s.to_string()).collect();
    assert_eq!(actual, expected);
}
