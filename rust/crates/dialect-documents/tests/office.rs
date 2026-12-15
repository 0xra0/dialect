// SPDX-License-Identifier: GPL-3.0-or-later
//! Round-trip tests for the ZIP-based formats (DOCX, ODT, EPUB).
//!
//! Minimal but structurally valid files are built here so the loaders are
//! exercised against their real container format rather than a stand-in.

use std::io::Write;
use std::path::PathBuf;

use dialect_documents::load_document;
use zip::write::SimpleFileOptions;

fn workdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dialect-office-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_zip(path: &PathBuf, entries: &[(&str, &str)]) {
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, contents) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(contents.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

fn read_zip_entry(path: &PathBuf, entry: &str) -> String {
    let file = std::fs::File::open(path).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut file = archive.by_name(entry).unwrap();
    let mut out = String::new();
    std::io::Read::read_to_string(&mut file, &mut out).unwrap();
    out
}

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

#[test]
fn docx_roundtrip_translates_runs() {
    let dir = workdir("docx");
    let source = dir.join("doc.docx");
    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<w:document xmlns:w="{W_NS}"><w:body><w:p><w:r><w:t>Hello </w:t></w:r><w:r><w:t>world</w:t></w:r></w:p></w:body></w:document>"#
    );
    write_zip(
        &source,
        &[
            ("[Content_Types].xml", "<?xml version=\"1.0\"?><Types/>"),
            ("word/document.xml", &document_xml),
        ],
    );

    let mut doc = load_document(&source).unwrap();
    assert_eq!(doc.segments.len(), 1, "one paragraph = one segment");
    assert_eq!(doc.segments[0].text, "Hello world");

    doc.apply(0, "Привіт світ");
    let output = dir.join("out.docx");
    doc.save(&output).unwrap();

    let saved = read_zip_entry(&output, "word/document.xml");
    assert!(saved.contains("Привіт"), "translation missing: {saved}");
    assert!(!saved.contains("Hello"), "original text still present: {saved}");
    // The second run must remain, so formatting is not silently dropped.
    // The second run gains xml:space="preserve", so match the tag prefix.
    assert_eq!(saved.matches("<w:t").count(), 2, "runs lost: {saved}");
}

#[test]
fn docx_preserves_other_parts() {
    let dir = workdir("docx-parts");
    let source = dir.join("doc.docx");
    let doc = format!(r#"<?xml version="1.0"?><w:document xmlns:w="{W_NS}"><w:body><w:p><w:r><w:t>hi</w:t></w:r></w:p></w:body></w:document>"#);
    write_zip(
        &source,
        &[
            ("word/document.xml", &doc),
            ("word/styles.xml", "<styles><style/></styles>"),
        ],
    );

    let mut document = load_document(&source).unwrap();
    document.apply(0, "HELLO");
    let output = dir.join("out.docx");
    document.save(&output).unwrap();

    // Untouched parts must survive the rewrite.
    assert_eq!(read_zip_entry(&output, "word/styles.xml"), "<styles><style/></styles>");
}

#[test]
fn odt_roundtrip_translates_paragraph() {
    let dir = workdir("odt");
    let source = dir.join("doc.odt");
    let content = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0"
 xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
 <office:body><office:text><text:p>Hello paragraph</text:p><text:p>Second</text:p></office:text></office:body>
</office:document-content>"#;
    write_zip(
        &source,
        &[
            ("mimetype", "application/vnd.oasis.opendocument.text"),
            ("content.xml", content),
        ],
    );

    let mut doc = load_document(&source).unwrap();
    assert_eq!(doc.segments.len(), 2);
    doc.apply(0, "Привіт");
    doc.apply(1, "Другий");
    let output = dir.join("out.odt");
    doc.save(&output).unwrap();

    let saved = read_zip_entry(&output, "content.xml");
    assert!(saved.contains("Привіт"), "first paragraph: {saved}");
    assert!(saved.contains("Другий"), "second paragraph: {saved}");
    assert!(!saved.contains("Hello paragraph"), "original remains: {saved}");
    assert_eq!(read_zip_entry(&output, "mimetype"), "application/vnd.oasis.opendocument.text");
}

#[test]
fn epub_roundtrip_translates_pages() {
    let dir = workdir("epub");
    let source = dir.join("book.epub");
    write_zip(
        &source,
        &[
            ("mimetype", "application/epub+zip"),
            ("OEBPS/ch1.xhtml", "<html><body><p>Chapter one text</p></body></html>"),
            ("OEBPS/ch2.xhtml", "<html><body><p>Chapter two text</p></body></html>"),
        ],
    );

    let mut doc = load_document(&source).unwrap();
    assert_eq!(doc.segments.len(), 2, "one segment per page");
    doc.apply(0, "ROZMOVA JEDEN");
    doc.apply(1, "ROZMOVA DVA");
    let output = dir.join("out.epub");
    doc.save(&output).unwrap();

    let first = read_zip_entry(&output, "OEBPS/ch1.xhtml");
    let second = read_zip_entry(&output, "OEBPS/ch2.xhtml");
    assert!(first.contains("ROZMOVA JEDEN"), "page 1: {first}");
    assert!(second.contains("ROZMOVA DVA"), "page 2: {second}");
    assert!(!first.contains("Chapter one text"));
}

#[test]
fn epub_without_pages_is_rejected() {
    let dir = workdir("epub-empty");
    let source = dir.join("empty.epub");
    write_zip(&source, &[("mimetype", "application/epub+zip")]);
    assert!(load_document(&source).is_err());
}
