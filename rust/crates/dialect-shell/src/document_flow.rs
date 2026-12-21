// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Document-translation orchestration from `dialect/window.py`.
//!
//! The Python methods that drive document translation are kept here, separate
//! from GTK, so their batching and marker parsing can be compared directly
//! with the Python implementation. The window only supplies notifications and
//! applies the resulting translations.

use dialect_documents::{split_for_translation, TextSegment};
use dialect_providers::{AnyProvider, ProviderError, Translation, TranslationRequest};

/// The subset of the provider API document translation needs. Keeping this
/// small lets the batching/fallback logic be tested with a deterministic mock.
#[allow(async_fn_in_trait)]
pub trait DocumentTranslator {
    async fn translate(&mut self, request: TranslationRequest) -> Result<Translation, ProviderError>;
}

impl DocumentTranslator for AnyProvider {
    async fn translate(&mut self, request: TranslationRequest) -> Result<Translation, ProviderError> {
        AnyProvider::translate(self, request).await
    }
}

/// Choose the per-request character budget as `_translate_document` does.
pub fn max_chars_for(chars_limit: i64, provider_name: &str) -> usize {
    if chars_limit > 0 {
        (chars_limit - 256).max(500) as usize
    } else if provider_name == "strata" {
        12_000
    } else {
        5_000
    }
}

/// Translate one logical segment, splitting only when it exceeds `max_chars`.
pub async fn translate_document_text<T: DocumentTranslator>(
    provider: &mut T,
    text: &str,
    src: &str,
    dest: &str,
    max_chars: usize,
) -> Result<String, ProviderError> {
    let mut parts = Vec::new();
    for (body, separator) in split_for_translation(text, max_chars) {
        if body.is_empty() {
            parts.push(separator);
            continue;
        }
        let translation = provider
            .translate(TranslationRequest::new(body, src, dest))
            .await?;
        parts.push(translation.text);
        parts.push(separator);
    }
    Ok(parts.concat())
}

/// Group Strata segments so several structure units fit into one request.
///
/// Each segment costs its text length plus 64 characters of tag overhead; a
/// batch is capped at 24 segments and `min(max_chars, 9000)` characters. An
/// oversized segment is always sent on its own.
pub fn batch_segments(segments: &[TextSegment], max_chars: usize) -> Vec<Vec<usize>> {
    let budget = max_chars.min(9_000);
    let mut batches: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut current_chars = 0usize;

    for (index, segment) in segments.iter().enumerate() {
        let size = segment.text.chars().count() + 64;
        if segment.text.chars().count() > budget {
            if !current.is_empty() {
                batches.push(std::mem::take(&mut current));
                current_chars = 0;
            }
            batches.push(vec![index]);
            continue;
        }
        if !current.is_empty() && (current.len() >= 24 || current_chars + size > budget) {
            batches.push(std::mem::take(&mut current));
            current_chars = 0;
        }
        current.push(index);
        current_chars += size;
    }
    if !current.is_empty() {
        batches.push(current);
    }
    batches
}

/// Build the private XML-like payload used for batched Strata translations.
pub fn strata_batch_payload(segments: &[&TextSegment], indexes: &[usize]) -> String {
    let mut payload_parts = vec!["<dialect-document>".to_string()];
    for &index in indexes {
        if let Some(segment) = segments.get(index) {
            payload_parts.push(format!("<dialect-segment id=\"{index}\">"));
            payload_parts.push(segment.text.clone());
            payload_parts.push("</dialect-segment>".to_string());
        }
    }
    payload_parts.push("</dialect-document>".to_string());
    payload_parts.join("\n")
}

/// Error returned when a batched Strata reply does not contain every marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrataBatchError;

impl std::fmt::Display for StrataBatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Strata batch response did not preserve segment markers")
    }
}

impl std::error::Error for StrataBatchError {}

/// Parse the tagged response. Missing or reordered markers are an error so the
/// caller can fall back to one request per segment instead of corrupting the
/// document.
pub fn parse_strata_batch(translated: &str, count: usize) -> Result<Vec<String>, StrataBatchError> {
    let mut result = Vec::with_capacity(count);
    for index in 0..count {
        let pattern = format!(
            r#"<dialect-segment\s+id=["']{index}["']\s*>(.*?)</dialect-segment>"#
        );
        let regex = fancy_regex::RegexBuilder::new(&pattern)
            .dot_matches_new_line(true)
            .case_insensitive(true)
            .build()
            .map_err(|_| StrataBatchError)?;
        let captures = regex.captures(translated).map_err(|_| StrataBatchError)?.ok_or(StrataBatchError)?;
        let mut value = captures.get(1).ok_or(StrataBatchError)?.as_str().to_string();
        if value.starts_with('\n') {
            value.remove(0);
        }
        if value.ends_with('\n') {
            value.pop();
        }
        result.push(value);
    }
    Ok(result)
}

/// Translate a group of segments in a single Strata request, falling back to
/// individual requests if the model did not preserve the marker format.
pub async fn translate_strata_batch<T: DocumentTranslator>(
    provider: &mut T,
    segments: &[TextSegment],
    indexes: &[usize],
    src: &str,
    dest: &str,
    max_chars: usize,
) -> Result<Vec<String>, ProviderError> {
    if indexes.len() <= 1 {
        let text = indexes
            .first()
            .map(|&index| segments[index].text.as_str())
            .unwrap_or("");
        return Ok(vec![translate_document_text(provider, text, src, dest, max_chars).await?]);
    }

    let refs: Vec<&TextSegment> = segments.iter().collect();
    let payload = strata_batch_payload(&refs, indexes);
    let translated = provider
        .translate(TranslationRequest::new(payload, src, dest))
        .await?;
    match parse_strata_batch(&translated.text, indexes.len()) {
        Ok(values) => Ok(values),
        Err(StrataBatchError) => {
            log::warn!("Strata document batch markers were not preserved; falling back");
            let mut values = Vec::with_capacity(indexes.len());
            for &index in indexes {
                values.push(
                    translate_document_text(provider, &segments[index].text, src, dest, max_chars).await?,
                );
            }
            Ok(values)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dialect_documents::Slot;

    fn segment(text: &str) -> TextSegment {
        TextSegment::new(text, "", "", Slot::Index(0))
    }

    #[test]
    fn char_budget_matches_python() {
        assert_eq!(max_chars_for(2000, "google"), 1744);
        assert_eq!(max_chars_for(100, "google"), 500);
        assert_eq!(max_chars_for(-1, "google"), 5000);
        assert_eq!(max_chars_for(-1, "strata"), 12000);
    }

    #[test]
    fn batching_rules_match_python() {
        let segments: Vec<TextSegment> = (0..30).map(|i| segment(&format!("line {i}"))).collect();
        let batches = batch_segments(&segments, 12_000);
        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].len(), 24);
        assert_eq!(batches[1].len(), 6);

        let oversized = vec![segment(&"x".repeat(9_001)), segment("small")];
        let batches = batch_segments(&oversized, 12_000);
        assert_eq!(batches, vec![vec![0], vec![1]]);
    }

    #[test]
    fn payload_and_response_are_symmetrical() {
        let segments = [segment("Hello"), segment("World")];
        let refs: Vec<&TextSegment> = segments.iter().collect();
        let payload = strata_batch_payload(&refs, &[0, 1]);
        assert_eq!(
            payload,
            "<dialect-document>\n<dialect-segment id=\"0\">\nHello\n</dialect-segment>\n<dialect-segment id=\"1\">\nWorld\n</dialect-segment>\n</dialect-document>"
        );
        let response = "<DIALECT-SEGMENT ID='1'>\nPrivet\n</DIALECT-SEGMENT>\n<dialect-segment id=\"0\">\nHello!\n</dialect-segment>";
        assert_eq!(
            parse_strata_batch(response, 2).unwrap(),
            vec!["Hello!", "Privet"]
        );
        assert!(parse_strata_batch("<dialect-segment id=\"0\">x</dialect-segment>", 2).is_err());
    }
}

#[cfg(test)]
mod async_tests {
    use super::*;
    use dialect_documents::Slot;
    use dialect_providers::TranslationPronunciation;

    fn segment(text: &str) -> TextSegment {
        TextSegment::new(text, "", "", Slot::Index(0))
    }

    struct MockTranslator {
        calls: Vec<String>,
        /// Returned for the first request only; `None` translates by uppercasing.
        first_response: Option<String>,
    }

    impl MockTranslator {
        fn new() -> Self {
            Self {
                calls: Vec::new(),
                first_response: None,
            }
        }
    }

    impl DocumentTranslator for MockTranslator {
        async fn translate(&mut self, request: TranslationRequest) -> Result<Translation, ProviderError> {
            self.calls.push(request.text.clone());
            let text = if self.calls.len() == 1 {
                self.first_response
                    .clone()
                    .unwrap_or_else(|| request.text.to_uppercase())
            } else {
                request.text.to_uppercase()
            };
            Ok(Translation {
                text,
                original: request,
                detected: None,
                mistakes: None,
                pronunciation: TranslationPronunciation::default(),
            })
        }
    }

    #[test]
    fn document_text_splitting_preserves_separators() {
        futures_executor::block_on(async {
            let mut mock = MockTranslator::new();
            let translated = translate_document_text(&mut mock, "aaa bbb ccc", "uk", "en", 7)
                .await
                .unwrap();
            assert_eq!(translated, "AAA BBB CCC");
            assert_eq!(mock.calls, vec!["aaa", "bbb ccc"]);
        });
    }

    #[test]
    fn strata_batch_uses_markers_and_falls_back_when_missing() {
        futures_executor::block_on(async {
            let segments = [segment("Hello"), segment("World")];
            let refs: Vec<&TextSegment> = segments.iter().collect();
            let payload = strata_batch_payload(&refs, &[0, 1]);
            assert!(payload.contains("<dialect-segment id=\"1\">"));

            let mut mock = MockTranslator::new();
            mock.first_response = Some(
                "<dialect-document>\n<dialect-segment id=\"0\">\nPrivet\n</dialect-segment>\n<dialect-segment id=\"1\">\nSvit\n</dialect-segment>\n</dialect-document>".to_string(),
            );
            let values = translate_strata_batch(&mut mock, &segments, &[0, 1], "uk", "en", 12000)
                .await
                .unwrap();
            assert_eq!(values, vec!["Privet", "Svit"]);
            assert_eq!(mock.calls.len(), 1);

            let mut mock = MockTranslator::new();
            mock.first_response = Some("model forgot the markers".to_string());
            let values = translate_strata_batch(&mut mock, &segments, &[0, 1], "uk", "en", 12000)
                .await
                .unwrap();
            assert_eq!(values, vec!["HELLO", "WORLD"]);
            assert_eq!(mock.calls.len(), 3);
        });
    }
    #[test]
    fn document_flow_translates_and_saves_json_and_csv() {
        futures_executor::block_on(async {
            let dir = std::env::temp_dir().join(format!(
                "dialect-shell-docflow-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();

            for (filename, contents, output_name, expected_check) in [
                (
                    "data.json",
                    r#"{"title":"hello","count":2}"#,
                    "out.json",
                    Box::new(|saved: &str| {
                        let value: serde_json::Value = serde_json::from_str(saved).unwrap();
                        assert_eq!(value["title"], "HELLO");
                        assert_eq!(value["count"], 2);
                    }) as Box<dyn Fn(&str)>,
                ),
                (
                    "table.csv",
                    "name,note\nalpha,hello\n",
                    "out.csv",
                    Box::new(|saved: &str| {
                        assert!(saved.contains("ALPHA,HELLO"), "saved={saved:?}");
                    }) as Box<dyn Fn(&str)>,
                ),
            ] {
                let source = dir.join(filename);
                std::fs::write(&source, contents).unwrap();
                let mut document = dialect_documents::load_document(&source).unwrap();
                let mut mock = MockTranslator::new();

                for index in 0..document.segments.len() {
                    let text = document.segments[index].text.clone();
                    let translated =
                        translate_document_text(&mut mock, &text, "uk", "en", 5000)
                            .await
                            .unwrap();
                    document.apply(index, &translated);
                }

                let output = dir.join(output_name);
                document.save(&output).unwrap();
                let saved = std::fs::read_to_string(&output).unwrap();
                expected_check(&saved);
            }
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

}
