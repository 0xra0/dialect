// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Office formats: DOCX, ODT and EPUB (`_docx_document`, `_odt_document`,
//! `_epub_document`).
//!
//! Each format is a ZIP of XML parts. A paragraph's runs are joined into one
//! translatable string; the translation is written back across those runs by
//! length, mirroring `_distribute_translation` so inline formatting keeps its
//! place inside the paragraph. EPUB pages are patched through the shared
//! [`crate::markup::HtmlPage`] so HTML behaviour is identical everywhere.

use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::path::Path;

use xmltree::{Element, XMLNode};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::markup::HtmlPage;
use crate::text::{is_translatable_text, make_segment};
use crate::{Backing, DocumentError, OfficeNode, Slot, StructuredDocument, XmlPart};

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const TEXT_NS: &str = "urn:oasis:names:tc:opendocument:xmlns:text:1.0";
/// `xmltree` writes attribute names verbatim, so the prefixed form is used
/// directly: a `{namespace}local` key would be emitted literally and produce
/// invalid OOXML.
const XML_SPACE_ATTR: &str = "xml:space";

type Parts = BTreeMap<String, Vec<u8>>;

fn read_zip(path: &Path) -> Result<(Vec<String>, Parts), DocumentError> {
    let bytes = std::fs::read(path)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| DocumentError::invalid(format!("Invalid ZIP-based document: {e}")))?;
    let mut order = Vec::new();
    let mut parts = BTreeMap::new();
    for index in 0..archive.len() {
        let mut file = archive
            .by_index(index)
            .map_err(|e| DocumentError::invalid(format!("Invalid ZIP-based document: {e}")))?;
        let name = file
            .name()
            .map_err(|e| DocumentError::invalid(format!("Invalid ZIP-based document: {e}")))?
            .to_string();
        let mut buffer = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut buffer)?;
        order.push(name.clone());
        parts.insert(name, buffer);
    }
    Ok((order, parts))
}

fn write_zip(path: &Path, order: &[String], parts: &Parts) -> Result<(), DocumentError> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for name in order {
        let Some(data) = parts.get(name) else { continue };
        writer
            .start_file(name.as_str(), options)
            .map_err(|e| DocumentError::invalid(e.to_string()))?;
        writer.write_all(data).map_err(|e| DocumentError::invalid(e.to_string()))?;
    }
    let cursor = writer.finish().map_err(|e| DocumentError::invalid(e.to_string()))?;
    std::fs::write(path, cursor.into_inner())?;
    Ok(())
}


/// True when `element` is the `local` element in namespace `ns`.
///
/// `xmltree` keeps the namespace in `Element::namespace` and only the local
/// name in `Element::name`; it never uses the `{ns}local` form.
fn is_ns(element: &Element, ns: &str, local_name: &str) -> bool {
    element.name == local_name && element.namespace.as_deref() == Some(ns)
}

fn element_positions(element: &Element) -> Vec<usize> {
    element
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, XMLNode::Element(_)))
        .map(|(i, _)| i)
        .collect()
}

fn get_element<'a>(root: &'a Element, path: &[usize]) -> Option<&'a Element> {
    let mut node = root;
    for index in path {
        let position = *element_positions(node).get(*index)?;
        node = match &node.children[position] {
            XMLNode::Element(child) => child,
            _ => return None,
        };
    }
    Some(node)
}

fn get_element_mut<'a>(root: &'a mut Element, path: &[usize]) -> Option<&'a mut Element> {
    let mut node = root;
    for index in path {
        let position = *element_positions(node).get(*index)?;
        node = match &mut node.children[position] {
            XMLNode::Element(child) => child,
            _ => return None,
        };
    }
    Some(node)
}

fn find_all(root: &Element, ns: &str, name: &str, out: &mut Vec<Vec<usize>>, path: &mut Vec<usize>) {
    for (index, position) in element_positions(root).into_iter().enumerate() {
        let XMLNode::Element(child) = &root.children[position] else { continue };
        path.push(index);
        if is_ns(child, ns, name) {
            out.push(path.clone());
        }
        find_all(child, ns, name, out, path);
        path.pop();
    }
}

/// `_distribute_translation`: split `value` across slots proportional to the
/// original lengths, so the last slot receives the remainder.
pub fn distribute(value: &str, lengths: &[usize]) -> Vec<String> {
    if lengths.is_empty() {
        return Vec::new();
    }
    let lengths: Vec<usize> = lengths.iter().map(|l| (*l).max(1)).collect();
    let total: usize = lengths.iter().sum();
    let chars: Vec<char> = value.chars().collect();
    let mut cursor = 0usize;
    let mut out = Vec::with_capacity(lengths.len());

    for (index, length) in lengths.iter().enumerate() {
        if index == lengths.len() - 1 {
            out.push(chars[cursor..].iter().collect());
            break;
        }
        let cumulative: usize = lengths[..=index].iter().sum();
        let target = (chars.len() as f64 * cumulative as f64 / total as f64).round() as usize;
        let target = target.clamp(cursor, chars.len());
        out.push(chars[cursor..target].iter().collect());
        cursor = target;
        let _ = length;
    }
    out
}

// ---------------------------------------------------------------------------
// DOCX
// ---------------------------------------------------------------------------

/// Text positions inside one paragraph: its `<w:t>` runs, plus `<w:instrText>`
/// tails that belong to the paragraph's flow.
fn docx_nodes(paragraph: &Element, paragraph_path: &[usize]) -> Vec<(OfficeNode, String)> {
    let mut nodes: Vec<(OfficeNode, String)> = Vec::new();

    fn walk(node: &Element, path: &mut Vec<usize>, nodes: &mut Vec<(OfficeNode, String)>) {
        let positions = element_positions(node);
        for (index, position) in positions.into_iter().enumerate() {
            let XMLNode::Element(child) = &node.children[position] else { continue };
            path.push(index);
            if is_ns(child, W_NS, "t") {
                if let Some(text) = child.get_text() {
                    nodes.push((
                        OfficeNode { path: path.clone(), kind: XmlPart::Text, len: text.chars().count() },
                        text.to_string(),
                    ));
                }
            }
            walk(child, path, nodes);
            path.pop();
        }
    }

    walk(paragraph, &mut paragraph_path.to_vec(), &mut nodes);
    nodes
}

pub fn docx(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let (order, parts) = read_zip(path)?;
    if !parts.contains_key("word/document.xml") {
        return Err(DocumentError::invalid("This DOCX has no word/document.xml."));
    }

    let names: Vec<String> = order
        .iter()
        .filter(|name| {
            name.as_str() == "word/document.xml"
                || matches!(name.as_str(), "word/footnotes.xml" | "word/endnotes.xml" | "word/comments.xml")
                || ((name.starts_with("word/header") || name.starts_with("word/footer")) && name.ends_with(".xml"))
        })
        .cloned()
        .collect();

    let mut trees: BTreeMap<String, Element> = BTreeMap::new();
    let mut segments = Vec::new();

    for name in &names {
        let Some(raw) = parts.get(name) else { continue };
        let Some(root) = Element::parse(raw.as_slice()).ok() else { continue };

        let mut paragraphs = Vec::new();
        find_all(&root, W_NS, "p", &mut paragraphs, &mut Vec::new());

        for paragraph_path in paragraphs {
            let Some(paragraph) = get_element(&root, &paragraph_path) else { continue };
            let slots = docx_nodes(paragraph, &paragraph_path);
            if slots.is_empty() {
                continue;
            }
            let raw_text: String = slots.iter().map(|(_, text)| text.as_str()).collect();
            if !is_translatable_text(&raw_text) {
                continue;
            }

            let nodes: Vec<OfficeNode> = slots.iter().map(|(node, _)| node.clone()).collect();
            if let Some(segment) = make_segment(&raw_text, Slot::Office { part: name.clone(), nodes }) {
                segments.push(segment);
            }
        }
        trees.insert(name.clone(), root);
    }

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        "DOCX",
        segments,
        Box::new(OfficeBacking { order, parts, trees, flavor: Flavor::Docx }),
    ))
}

// ---------------------------------------------------------------------------
// ODT
// ---------------------------------------------------------------------------

/// ODT paragraphs hold text both directly and inside `text:span` children;
/// both are slots of the same paragraph flow.
fn odt_nodes(paragraph: &Element, paragraph_path: &[usize]) -> Vec<(OfficeNode, String)> {
    let mut nodes = Vec::new();

    if let Some(XMLNode::Text(text)) = paragraph.children.first() {
        nodes.push((
            OfficeNode { path: paragraph_path.to_vec(), kind: XmlPart::Text, len: text.chars().count() },
            text.clone(),
        ));
    }

    fn walk(node: &Element, path: &mut Vec<usize>, nodes: &mut Vec<(OfficeNode, String)>) {
        let positions = element_positions(node);
        for (index, position) in positions.into_iter().enumerate() {
            let XMLNode::Element(child) = &node.children[position] else { continue };
            path.push(index);
            walk(child, path, nodes);
            // A span's or link's tail continues the paragraph.
            if let Some(XMLNode::Text(tail)) = node.children.get(position + 1) {
                if !tail.is_empty() {
                    let mut tail_path = path.clone();
                    tail_path.push(position + 1);
                    nodes.push((
                        OfficeNode { path: tail_path, kind: XmlPart::Tail, len: tail.chars().count() },
                        tail.clone(),
                    ));
                }
            }
            path.pop();
        }
    }

    walk(paragraph, &mut paragraph_path.to_vec(), &mut nodes);
    nodes
}

pub fn odt(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let (order, parts) = read_zip(path)?;
    let raw = parts
        .get("content.xml")
        .ok_or_else(|| DocumentError::invalid("This ODT has no content.xml."))?;
    let root = Element::parse(raw.as_slice())
        .map_err(|_| DocumentError::invalid("Invalid ODT content.xml"))?;

    let mut paragraphs = Vec::new();
    for name in ["p", "h"] {
        find_all(&root, TEXT_NS, name, &mut paragraphs, &mut Vec::new());
    }

    let mut segments = Vec::new();
    for paragraph_path in paragraphs {
        let Some(paragraph) = get_element(&root, &paragraph_path) else { continue };
        let slots = odt_nodes(paragraph, &paragraph_path);
        if slots.is_empty() {
            continue;
        }
        let raw_text: String = slots.iter().map(|(_, text)| text.as_str()).collect();
        if !is_translatable_text(&raw_text) {
            continue;
        }

        let nodes: Vec<OfficeNode> = slots.iter().map(|(node, _)| node.clone()).collect();
        if let Some(segment) = make_segment(&raw_text, Slot::Office { part: "content.xml".to_string(), nodes }) {
            segments.push(segment);
        }
    }

    let mut trees = BTreeMap::new();
    trees.insert("content.xml".to_string(), root);

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        "ODT",
        segments,
        Box::new(OfficeBacking { order, parts, trees, flavor: Flavor::Odt }),
    ))
}

// ---------------------------------------------------------------------------
// EPUB
// ---------------------------------------------------------------------------

pub fn epub(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let (order, parts) = read_zip(path)?;

    let mut pages: Vec<(String, HtmlPage)> = Vec::new();
    let mut segments = Vec::new();

    for (name, raw) in &parts {
        let lower = name.to_lowercase();
        if !(lower.ends_with(".html") || lower.ends_with(".htm") || lower.ends_with(".xhtml")) {
            continue;
        }
        let Some((text, _encoding)) = crate::encoding::decode(raw) else { continue };
        let Ok(page) = HtmlPage::parse(&text) else { continue };

        let page_index = pages.len();
        let page_segments = page.segments(|ordinal| Slot::Epub { page: page_index, ordinal });
        if page_segments.is_empty() {
            continue;
        }
        segments.extend(page_segments);
        pages.push((name.clone(), page));
    }

    if pages.is_empty() {
        return Err(DocumentError::invalid("This EPUB contains no readable HTML/XHTML text pages."));
    }

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        "EPUB",
        segments,
        Box::new(EpubBacking { order, parts, pages }),
    ))
}

// ---------------------------------------------------------------------------
// Backings
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flavor {
    Docx,
    Odt,
}

/// Writer for DOCX and ODT: patch the addressed nodes of a paragraph, then
/// re-serialize the part and rebuild the ZIP in its original entry order.
struct OfficeBacking {
    order: Vec<String>,
    parts: Parts,
    trees: BTreeMap<String, Element>,
    flavor: Flavor,
}

/// Write one addressed node. A free function (not `&self`) so it can run
/// while `self.trees` is mutably borrowed.
///
/// `XmlPart::Text` addresses, by kind:
/// * DOCX — the `<w:t>` run itself;
/// * ODT  — the paragraph, whose leading text child is replaced.
///
/// `XmlPart::Tail` always addresses a specific text child index.
fn apply_node(flavor: Flavor, root: &mut Element, node: &OfficeNode, value: &str) {
    match (flavor, node.kind) {
        (Flavor::Odt, XmlPart::Text) => {
            if let Some(paragraph) = get_element_mut(root, &node.path) {
                if matches!(paragraph.children.first(), Some(XMLNode::Text(_))) {
                    paragraph.children[0] = XMLNode::Text(value.to_string());
                } else {
                    paragraph.children.insert(0, XMLNode::Text(value.to_string()));
                }
            }
        }
        (Flavor::Docx, XmlPart::Text) => {
            if let Some(element) = get_element_mut(root, &node.path) {
                if value.starts_with(' ') || value.ends_with(' ') {
                    element
                        .attributes
                        .insert(XML_SPACE_ATTR.to_string(), "preserve".to_string());
                } else {
                    element.attributes.remove(XML_SPACE_ATTR);
                }
                element.children.clear();
                element.children.push(XMLNode::Text(value.to_string()));
            }
        }
        (_, XmlPart::Tail) => {
            let Some((&last, parent_path)) = node.path.split_last() else { return };
            if let Some(parent) = get_element_mut(root, parent_path) {
                if let Some(XMLNode::Text(text)) = parent.children.get_mut(last) {
                    *text = value.to_string();
                }
            }
        }
    }
}

impl Backing for OfficeBacking {
    fn apply(&mut self, slot: &Slot, value: &str) {
        let Slot::Office { part, nodes } = slot else { return };
        let Some(root) = self.trees.get_mut(part) else { return };

        let lengths: Vec<usize> = nodes.iter().map(|n| n.len).collect();
        let chunks = distribute(value, &lengths);
        let flavor = self.flavor;
        for (node, chunk) in nodes.iter().zip(chunks.iter()) {
            apply_node(flavor, root, node, chunk);
        }
    }

    fn save(&self, path: &Path) -> Result<(), DocumentError> {
        let mut parts = self.parts.clone();
        for (name, root) in &self.trees {
            let mut bytes = Vec::new();
            root.write_with_config(
                &mut bytes,
                xmltree::EmitterConfig::new()
                    .write_document_declaration(true)
                    .perform_indent(false),
            )
            .map_err(|e| DocumentError::invalid(e.to_string()))?;
            parts.insert(name.clone(), bytes);
        }
        write_zip(path, &self.order, &parts)
    }
}

struct EpubBacking {
    order: Vec<String>,
    parts: Parts,
    pages: Vec<(String, HtmlPage)>,
}

impl Backing for EpubBacking {
    fn apply(&mut self, slot: &Slot, value: &str) {
        let Slot::Epub { page, ordinal } = slot else { return };
        if let Some((_, html)) = self.pages.get_mut(*page) {
            html.apply(*ordinal, value);
        }
    }

    fn save(&self, path: &Path) -> Result<(), DocumentError> {
        let mut parts = self.parts.clone();
        for (name, page) in &self.pages {
            parts.insert(name.clone(), page.to_html()?);
        }
        write_zip(path, &self.order, &parts)
    }
}
