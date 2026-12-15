// SPDX-License-Identifier: GPL-3.0-or-later
//! Round-trip tests: loading a document, applying a translation, and saving
//! must put the translated text into the output in the right place.
//!
//! Each test asserts the *translated* text appears and the original does not,
//! so an `apply` that silently does nothing cannot pass.

use std::path::PathBuf;

use dialect_documents::load_document;

fn workdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dialect-doc-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Translate every segment by upper-casing it, then save and read back.
fn roundtrip(name: &str, filename: &str, contents: &[u8]) -> (String, usize) {
    let dir = workdir(name);
    let source = dir.join(filename);
    std::fs::write(&source, contents).unwrap();

    let mut document = load_document(&source).expect("loads");
    let count = document.segments.len();
    assert!(count > 0, "{filename} should expose translatable segments");

    let translations: Vec<String> = document.segments.iter().map(|s| s.text.to_uppercase()).collect();
    for (index, value) in translations.iter().enumerate() {
        document.apply(index, value);
    }

    let output = dir.join(format!("out-{filename}"));
    document.save(&output).expect("saves");
    let bytes = std::fs::read(&output).unwrap();
    (String::from_utf8_lossy(&bytes).into_owned(), count)
}

#[test]
fn plain_text_roundtrip_preserves_paragraphs() {
    let (saved, _) = roundtrip("plain", "note.txt", b"hello world\n\n  second paragraph  \n");
    assert!(saved.contains("HELLO WORLD"), "translation missing: {saved:?}");
    assert!(saved.contains("SECOND PARAGRAPH"), "translation missing: {saved:?}");
    assert!(saved.contains("\n\n  "), "paragraph spacing changed: {saved:?}");
    assert!(!saved.contains("hello world"), "original text still present");
}

#[test]
fn json_roundtrip_keeps_structure_and_order() {
    let input = br#"{"title": "hello", "nested": {"text": "world"}, "list": ["one", 2]}"#;
    let (saved, _) = roundtrip("json", "data.json", input);
    let parsed: serde_json::Value = serde_json::from_str(&saved).expect("valid JSON out");
    assert_eq!(parsed["title"], "HELLO");
    assert_eq!(parsed["nested"]["text"], "WORLD");
    assert_eq!(parsed["list"][0], "ONE");
    assert_eq!(parsed["list"][1], 2, "numbers must not be rewritten");

    let title_pos = saved.find("\"title\"").unwrap();
    let nested_pos = saved.find("\"nested\"").unwrap();
    let list_pos = saved.find("\"list\"").unwrap();
    assert!(title_pos < nested_pos && nested_pos < list_pos, "key order changed: {saved}");
}

#[test]
fn json_compact_input_stays_compact() {
    let (saved, _) = roundtrip("json-compact", "c.json", br#"{"a":"hi"}"#);
    assert_eq!(saved, r#"{"a":"HI"}"#);
}

#[test]
fn csv_roundtrip_keeps_rows_and_columns() {
    let (saved, _) = roundtrip("csv", "t.csv", b"name,note\nalpha,hello\nbeta,\"world, with comma\"\n");
    assert!(saved.contains("ALPHA,HELLO"), "row wrong: {saved:?}");
    assert!(saved.contains("BETA,\"WORLD, WITH COMMA\""), "quoted cell wrong: {saved:?}");
}

#[test]
fn srt_roundtrip_preserves_timings() {
    let input = b"1\n00:00:01,000 --> 00:00:02,000\nhello there\n\n2\n00:00:03,000 --> 00:00:04,000\nsecond line\n";
    let (saved, count) = roundtrip("srt", "sub.srt", input);
    assert_eq!(count, 2, "each cue is one segment");
    assert!(saved.contains("HELLO THERE"), "cue 1 not translated: {saved:?}");
    assert!(saved.contains("SECOND LINE"), "cue 2 not translated: {saved:?}");
    assert!(saved.contains("00:00:01,000 --> 00:00:02,000"), "timing line modified");
}

#[test]
fn kv_roundtrip_skips_booleans_urls_and_paths() {
    let input = b"title = hello world\nenabled = true\nurl = https://example.com/x\npath = /usr/bin\n# comment here\n";
    let (saved, count) = roundtrip("kv", "conf.ini", input);
    assert_eq!(count, 1, "only the title is translatable");
    assert!(saved.contains("title = HELLO WORLD"), "value not translated: {saved:?}");
    assert!(saved.contains("enabled = true"), "boolean changed: {saved:?}");
    assert!(saved.contains("https://example.com/x"), "url changed: {saved:?}");
    assert!(saved.contains("/usr/bin"), "path changed: {saved:?}");
    assert!(saved.contains("# comment here"), "comment changed: {saved:?}");
}

#[test]
fn html_roundtrip_skips_code_and_script() {
    let input = b"<html><body><p>hello</p><code>do not touch</code><script>var x = 1;</script></body></html>";
    let (saved, count) = roundtrip("html", "page.html", input);
    assert_eq!(count, 1, "only the paragraph text is translatable");
    assert!(saved.contains("HELLO"), "paragraph not translated: {saved:?}");
    assert!(saved.contains("do not touch"), "code text was translated: {saved:?}");
    assert!(saved.contains("var x = 1;"), "script text was translated: {saved:?}");
}

#[test]
fn xml_roundtrip_preserves_tags_and_tails() {
    let input = b"<?xml version=\"1.0\"?><root><p>hello <b>bold</b> tail</p></root>";
    let (saved, count) = roundtrip("xml", "doc.xml", input);
    assert_eq!(count, 3, "text, inline run, and tail are separate segments");
    assert!(saved.contains("<b>"), "inline tag lost: {saved:?}");
    assert!(saved.contains("HELLO"), "text not translated: {saved:?}");
    assert!(saved.contains("BOLD"), "inline text not translated: {saved:?}");
}
