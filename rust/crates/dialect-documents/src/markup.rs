// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! XML and HTML loaders (`_xml_document`, `_html_document`).
//!
//! XML uses `xmltree`, whose model matches ElementTree: an element's leading
//! text is its first `Text` child, and its "tail" is the `Text` node that
//! follows it inside the parent. HTML uses a mutable html5ever `RcDom`, the
//! equivalent of BeautifulSoup's mutable tree.

use std::path::Path;

use html5ever::tendril::TendrilSink;
use markup5ever_rcdom::{Handle, NodeData, RcDom, SerializableHandle};
use xmltree::XMLNode;

use crate::plain::read_text;
use crate::text::{is_translatable_text, make_segment};
use crate::{Backing, DocumentError, Slot, StructuredDocument, XmlPart};

pub fn is_html_extension(suffix: &str) -> bool {
    crate::text::HTML_EXTENSIONS.contains(&suffix)
}

const SKIP_ELEMENTS: &[&str] = &["script", "style", "code", "pre", "kbd", "samp", "svg", "math"];

// ---------------------------------------------------------------------------
// XML
// ---------------------------------------------------------------------------

pub fn xml(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let (text, _encoding) = read_text(path)?;
    let mut root = xmltree::Element::parse(text.as_bytes())
        .map_err(|e| DocumentError::invalid(format!("Invalid XML: {e}")))?;

    let mut segments = Vec::new();
    collect_xml(&mut root, &mut Vec::new(), &mut segments);

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        "XML",
        segments,
        Box::new(XmlBacking { root }),
    ))
}

fn local_name(node: &xmltree::Element) -> String {
    node.name.rsplit(':').next().unwrap_or(&node.name).to_lowercase()
}

/// Position of the `index`-th element child (text children do not count).
fn nth_element_position(children: &[XMLNode], index: usize) -> Option<usize> {
    children
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, XMLNode::Element(_)))
        .nth(index)
        .map(|(position, _)| position)
}

fn leading_text(node: &xmltree::Element) -> String {
    match node.children.first() {
        Some(XMLNode::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

fn collect_xml(node: &mut xmltree::Element, path: &mut Vec<usize>, segments: &mut Vec<crate::TextSegment>) {
    if !SKIP_ELEMENTS.contains(&local_name(node).as_str()) {
        let raw = leading_text(node);
        if let Some(segment) = make_segment(&raw, Slot::Xml { path: path.clone(), part: XmlPart::Text }) {
            segments.push(segment);
        }
    }

    // In xmltree (as in ElementTree) an element's "tail" is the text node that
    // follows it inside its *parent*, not a child of the element itself.
    let element_positions: Vec<usize> = node
        .children
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c, XMLNode::Element(_)))
        .map(|(i, _)| i)
        .collect();

    for (index, position) in element_positions.into_iter().enumerate() {
        let tail = match node.children.get(position + 1) {
            Some(XMLNode::Text(text)) => Some(text.clone()),
            _ => None,
        };

        path.push(index);
        if let XMLNode::Element(child) = &mut node.children[position] {
            collect_xml(child, path, segments);
        }
        path.pop();

        if let Some(tail) = tail {
            let mut child_path = path.clone();
            child_path.push(index);
            if let Some(segment) = make_segment(&tail, Slot::Xml { path: child_path, part: XmlPart::Tail }) {
                segments.push(segment);
            }
        }
    }
}

struct XmlBacking {
    root: xmltree::Element,
}

impl Backing for XmlBacking {
    fn apply(&mut self, slot: &Slot, value: &str) {
        let Slot::Xml { path, part } = slot else { return };
        match part {
            XmlPart::Text => {
                if let Some(node) = resolve_xml(&mut self.root, path) {
                    set_leading_text(node, value);
                }
            }
            XmlPart::Tail => {
                // Tail spans belong to the element *before* this path's end.
                let (Some((&last, parent_path)), true) = (path.split_last(), !path.is_empty()) else {
                    return;
                };
                if let Some(parent) = resolve_xml(&mut self.root, parent_path) {
                    set_tail(parent, last, value);
                }
            }
        }
    }

    fn save(&self, path: &Path) -> Result<(), DocumentError> {
        let mut bytes = Vec::new();
        self.root
            .write_with_config(&mut bytes, xmltree::EmitterConfig::new().write_document_declaration(true))
            .map_err(|e| DocumentError::invalid(e.to_string()))?;
        std::fs::write(path, bytes)?;
        Ok(())
    }
}

fn resolve_xml<'a>(root: &'a mut xmltree::Element, path: &[usize]) -> Option<&'a mut xmltree::Element> {
    let mut node = root;
    for index in path {
        let position = nth_element_position(&node.children, *index)?;
        node = match &mut node.children[position] {
            XMLNode::Element(child) => child,
            _ => return None,
        };
    }
    Some(node)
}

fn set_leading_text(node: &mut xmltree::Element, value: &str) {
    if matches!(node.children.first(), Some(XMLNode::Text(_))) {
        node.children[0] = XMLNode::Text(value.to_string());
    } else {
        node.children.insert(0, XMLNode::Text(value.to_string()));
    }
}

/// Set the text that follows element `index` inside `parent`.
fn set_tail(parent: &mut xmltree::Element, index: usize, value: &str) {
    let Some(position) = nth_element_position(&parent.children, index) else { return };
    let next = position + 1;
    if matches!(parent.children.get(next), Some(XMLNode::Text(_))) {
        parent.children[next] = XMLNode::Text(value.to_string());
    } else if next >= parent.children.len() {
        parent.children.push(XMLNode::Text(value.to_string()));
    } else {
        parent.children.insert(next, XMLNode::Text(value.to_string()));
    }
}

// ---------------------------------------------------------------------------
// HTML
// ---------------------------------------------------------------------------

/// A parsed HTML page whose translatable text nodes can be patched in place.
///
/// Shared by the standalone HTML format and by EPUB, whose pages must be
/// re-serialized individually into their ZIP entries.
pub struct HtmlPage {
    dom: RcDom,
    handles: Vec<Handle>,
}

impl HtmlPage {
    pub fn parse(text: &str) -> Result<Self, DocumentError> {
        let dom = html5ever::parse_document(RcDom::default(), Default::default())
            .from_utf8()
            .read_from(&mut std::io::Cursor::new(text.as_bytes().to_vec()))
            .map_err(|e| DocumentError::invalid(format!("Invalid HTML: {e}")))?;

        let mut handles: Vec<Handle> = Vec::new();
        collect_html(&dom.document, false, &mut handles);
        Ok(Self { dom, handles })
    }

    /// `_html_soup_segments` over the collected text nodes.
    pub fn segments(&self, slot_for: impl Fn(usize) -> Slot) -> Vec<crate::TextSegment> {
        let mut segments = Vec::new();
        for (ordinal, handle) in self.handles.iter().enumerate() {
            let NodeData::Text { contents } = &handle.data else { continue };
            let raw = contents.borrow().to_string();
            if let Some(segment) = make_segment(&raw, slot_for(ordinal)) {
                segments.push(segment);
            }
        }
        segments
    }

    pub fn apply(&mut self, ordinal: usize, value: &str) {
        let Some(handle) = self.handles.get(ordinal) else { return };
        if let NodeData::Text { contents } = &handle.data {
            *contents.borrow_mut() = value.into();
        }
    }

    pub fn to_html(&self) -> Result<Vec<u8>, DocumentError> {
        let document: SerializableHandle = self.dom.document.clone().into();
        let mut bytes = Vec::new();
        html5ever::serialize(&mut bytes, &document, Default::default())
            .map_err(|e| DocumentError::invalid(e.to_string()))?;
        Ok(bytes)
    }
}

/// Count of translatable text nodes, used to address EPUB pages.
pub fn translatable_ordinals(page: &HtmlPage) -> usize {
    page.segments(Slot::Index).len()
}

pub fn html(path: &Path) -> Result<StructuredDocument, DocumentError> {
    let (text, _encoding) = read_text(path)?;
    let page = HtmlPage::parse(&text)?;
    let segments = page.segments(Slot::Index);

    Ok(StructuredDocument::new(
        path.to_path_buf(),
        "HTML",
        segments,
        Box::new(HtmlBacking { page }),
    ))
}

struct HtmlBacking {
    page: HtmlPage,
}

impl Backing for HtmlBacking {
    fn apply(&mut self, slot: &Slot, value: &str) {
        if let Slot::Index(index) = slot {
            self.page.apply(*index, value);
        }
    }

    fn save(&self, path: &Path) -> Result<(), DocumentError> {
        std::fs::write(path, self.page.to_html()?)?;
        Ok(())
    }
}

/// Collect translatable text nodes in document order, skipping code-like
/// elements and their subtrees.
fn collect_html(handle: &Handle, parent_skipped: bool, handles: &mut Vec<Handle>) {
    let skip = parent_skipped
        || match &handle.data {
            NodeData::Element { name, .. } => SKIP_ELEMENTS.contains(&name.local.as_ref()),
            _ => false,
        };

    if let NodeData::Text { contents } = &handle.data {
        if !skip && is_translatable_text(&contents.borrow()) {
            handles.push(handle.clone());
        }
    }

    let children: Vec<Handle> = handle.children.borrow().clone();
    for child in children {
        collect_html(&child, skip, handles);
    }
}
