// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/modules/google.py`.
//!
//! Two wire formats must stay byte-identical to the Python app:
//!
//! 1. The translate call posts `f.req=<dense JSON>` as a form body to
//!    `batchexecute`, and parses the reply by scanning for the token line the
//!    way `google.py` does — Google's reply is not plain JSON.
//! 2. Text-to-speech replicates `gTTS`: the same `jQ1olc` RPC, the same
//!    headers, the same 100-character chunking, and the same base64 audio
//!    extraction from the double-escaped response line.
//!
//! Everything after the JSON parse uses `Option` indexing in place of
//! Python's try/except, so a missing field yields `None` rather than a panic.

use std::path::PathBuf;

use crate::base::*;
use crate::settings::ProviderSettings;
use crate::modules::google_data::{TRANSLATE_TLDS, TTS_LANGS};
use crate::modules::tokenize;
use dialect_session::{Http, ProviderError};

const RPC_ID: &str = "MkEWBc";
const TTS_RPC: &str = "jQ1olc";
const CHARS_LIMIT: i64 = 2000;
const TTS_MAX_CHARS: usize = 100;

const TRANSLATE_HEADERS: &[(&str, &str)] = &[
    ("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)"),
    ("Referer", "https://translate.google.com"),
];

const TTS_HEADERS: &[(&str, &str)] = &[
    ("Referer", "http://translate.google.com/"),
    (
        "User-Agent",
        "Mozilla/5.0 (Windows NT 10.0; WOW64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/47.0.2526.106 Safari/537.36",
    ),
    ("Content-Type", "application/x-www-form-urlencoded;charset=utf-8"),
];

pub struct GoogleProvider {
    http: Http,
    settings: ProviderSettings,
    pub(crate) langs: LangRegistry,
    history: Vec<Translation>,
}

impl GoogleProvider {
    pub fn new() -> Self {
        Self {
            http: Http::new(),
            settings: ProviderSettings::new("google", ProviderDefaults::new(&[("instance_url", ""), ("api_key", "")])),
            langs: LangRegistry::new(),
            history: Vec::new(),
        }
    }

    fn translate_url(&self) -> String {
        let tld = TRANSLATE_TLDS[glib::random_int_range(0, TRANSLATE_TLDS.len() as i32) as usize];
        let host = format!("translate.google{tld}");
        // `google.py` appends "?" to the RPC path and then passes the result
        // through `format_url`, which prefixes "/" and appends the query.
        let base = format!("{host}/_/TranslateWebserverUi/data/batchexecute?");
        Self::format_url(
            &base,
            "",
            &[
                ("rpcids", RPC_ID),
                ("bl", "boq_translate-webserver_20201207.13_p0"),
                ("soc-app", "1"),
                ("soc-platform", "1"),
                ("soc-device", "1"),
                ("rt", "c"),
            ],
            false,
        )
    }

    /// `_build_rpc_request`: dense JSON, no spaces.
    fn build_rpc_request(text: &str, src: &str, dest: &str) -> String {
        let inner = serde_json::json!([[text, src, dest, true], [serde_json::Value::Null]]);
        let inner_str = serde_json::to_string(&inner).unwrap_or_default();
        let rpc = serde_json::json!([[[RPC_ID, inner_str, serde_json::Value::Null, "generic"]]]);
        serde_json::to_string(&rpc).unwrap_or_default()
    }

    /// Collect the batchexecute token line, mirroring `google.py`'s
    /// bracket-counting scan (which is quote-aware).
    fn extract_token_line(body: &str) -> String {
        let marker = format!("\"{RPC_ID}\"");
        let mut token_found = false;
        let mut counts = [0usize, 0usize];
        let mut resp = String::new();

        for line in body.split('\n') {
            let head_end = line.char_indices().nth(30).map(|(i, _)| i).unwrap_or(line.len());
            token_found = token_found || line[..head_end].contains(&marker);
            if !token_found {
                continue;
            }

            let mut escaped = false;
            let mut is_in_string = false;
            for ch in line.chars() {
                if ch == '"' && !escaped {
                    is_in_string = !is_in_string;
                }
                escaped = ch == '\\' && !escaped;
                if ch != '\\' {
                    escaped = false;
                }
                if !is_in_string {
                    match ch {
                        '[' => counts[0] += 1,
                        ']' => counts[1] += 1,
                        _ => {}
                    }
                }
            }

            resp.push_str(line);
            if counts[0] == counts[1] {
                break;
            }
        }
        resp
    }

    fn as_str(value: &serde_json::Value) -> Option<String> {
        value.as_str().map(str::to_string)
    }

    /// `parsed[1][0][0][5]`, with the Python `TypeError` fallback shape.
    fn translated_parts(parsed: &serde_json::Value) -> Vec<String> {
        if let Some(parts) = parsed
            .get(1)
            .and_then(|v| v.get(0))
            .and_then(|v| v.get(0))
            .and_then(|v| v.get(5))
            .and_then(|v| v.as_array())
        {
            return parts
                .iter()
                .map(|part| part.get(0).and_then(Self::as_str).unwrap_or_default())
                .collect();
        }
        parsed
            .get(1)
            .and_then(|v| v.get(0))
            .and_then(|v| v.get(1))
            .and_then(|v| v.get(0))
            .and_then(Self::as_str)
            .into_iter()
            .collect()
    }

    /// `_strip_html_tags`: remove tags and comment blocks, then HTML-escape.
    fn strip_html_tags(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'<' {
                if text[i..].starts_with("<!--") {
                    if let Some(end) = text[i + 4..].find("-->") {
                        i += 4 + end + 3;
                        continue;
                    }
                }
                if let Some(end) = text[i..].find('>') {
                    i += end + 1;
                    continue;
                }
            }
            let ch = text[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
        out.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\'', "&#x27;")
    }

    /// gTTS `_tokenize` + `_minimize`.
    fn tts_tokens(text: &str) -> Vec<String> {
        if text.chars().count() <= TTS_MAX_CHARS {
            return vec![text.to_string()];
        }
        let mut out = Vec::new();
        for sentence in tokenize::sentence_tokenize(text) {
            out.extend(tokenize::minimize(&sentence, " ", TTS_MAX_CHARS));
        }
        out.into_iter().filter(|t| !t.is_empty()).collect()
    }

    /// gTTS `_package_rpc`: `f.req=<quoted dense JSON>&`.
    fn package_tts_rpc(text: &str, lang: &str) -> String {
        let parameter = serde_json::json!([text, lang, serde_json::Value::Null, "null"]);
        let escaped = serde_json::to_string(&parameter).unwrap_or_default();
        let rpc = serde_json::json!([[[TTS_RPC, escaped, serde_json::Value::Null, "generic"]]]);
        let escaped_rpc = serde_json::to_string(&rpc).unwrap_or_default();
        format!("f.req={}&", percent_encode(&escaped_rpc))
    }

    /// gTTS `stream()`: pull base64 audio from each `jQ1olc` line.
    fn extract_audio(body: &str) -> Option<Vec<u8>> {
        let marker = "jQ1olc\",\"[\\\"";
        let mut audio = Vec::new();
        for line in body.split('\n') {
            if !line.contains(TTS_RPC) {
                continue;
            }
            let start = line.find(marker)? + marker.len();
            let end = line[start..].find('\\')? + start;
            audio.extend(decode_base64(&line[start..end])?);
        }
        if audio.is_empty() {
            None
        } else {
            Some(audio)
        }
    }
}

impl Default for GoogleProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureHelpers for GoogleProvider {}

impl Provider for GoogleProvider {
    fn name(&self) -> &'static str {
        "google"
    }
    fn prettyname(&self) -> &'static str {
        "Google"
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::TRANSLATION | Capabilities::TTS
    }
    fn features(&self) -> Features {
        Features::DETECTION | Features::MISTAKES | Features::PRONUNCIATION
    }
    fn src_languages(&self) -> &[String] {
        &self.langs.src_languages
    }
    fn dest_languages(&self) -> &[String] {
        &self.langs.dest_languages
    }
    fn settings(&self) -> &ProviderSettings {
        &self.settings
    }
    fn langs(&self) -> &LangRegistry {
        &self.langs
    }
    fn chars_limit(&self) -> i64 {
        CHARS_LIMIT
    }
    fn history(&self) -> &[Translation] {
        &self.history
    }
    fn history_mut(&mut self) -> &mut Vec<Translation> {
        &mut self.history
    }

    async fn init_trans(&mut self) -> ProviderResult<()> {
        let url = Self::format_url(
            "translate.google.com",
            "/translate_a/l",
            &[("client", "t"), ("alpha", "true")],
            false,
        );
        let response = self
            .http
            .get(&url, TRANSLATE_HEADERS)
            .await
            .map_err(request_err)?;

        let tl = response
            .get("tl")
            .and_then(|v| v.as_object())
            .ok_or_else(|| ProviderError::unexpected("missing tl in language list"))?;

        for (code, name) in tl {
            let normalized = self.normalize_lang_code(code);
            self.langs
                .add_lang(code, normalized, name.as_str(), true, true, false);
        }
        Ok(())
    }

    async fn init_tts(&mut self) -> ProviderResult<()> {
        for (code, name) in TTS_LANGS {
            self.langs
                .add_lang(code, self.normalize_lang_code(code), Some(name), false, false, true);
        }
        Ok(())
    }

    async fn translate(&mut self, request: TranslationRequest) -> ProviderResult<Translation> {
        let codes = self.langs.denormalize(&[&request.src, &request.dest]);
        let (src_lang, dest_lang) = (codes[0].clone(), codes[1].clone());

        let data = serde_json::json!({
            "f.req": Self::build_rpc_request(&request.text, &src_lang, &dest_lang),
        });

        let (_, body) = self
            .http
            .request_raw("POST", &self.translate_url(), Some(&data), TRANSLATE_HEADERS, true)
            .await
            .map_err(request_err)?;

        let text = String::from_utf8_lossy(&body).into_owned();
        let token_line = Self::extract_token_line(&text);
        if token_line.trim().is_empty() {
            return Err(ProviderError::unexpected("no batchexecute token line"));
        }

        let data: serde_json::Value = serde_json::from_str(&token_line)
            .map_err(|e| ProviderError::unexpected(format!("wrapper parse: {e}")))?;
        let inner = data
            .get(0)
            .and_then(|v| v.get(2))
            .and_then(Self::as_str)
            .ok_or_else(|| ProviderError::unexpected("missing batchexecute payload"))?;
        let parsed: serde_json::Value = serde_json::from_str(&inner)
            .map_err(|e| ProviderError::unexpected(format!("payload parse: {e}")))?;

        let parts = Self::translated_parts(&parsed);
        if parts.is_empty() {
            return Err(ProviderError::unexpected("empty translation payload"));
        }

        let mut translated = String::new();
        let mut first_iter = true;
        for part in &parts {
            if !part.chars().all(char::is_whitespace) && !first_iter {
                translated.push(' ');
            }
            first_iter = false;
            translated.push_str(part);
        }

        let mut src = parsed
            .get(1)
            .and_then(|v| v.as_array())
            .and_then(|a| a.last())
            .and_then(|v| v.get(1))
            .and_then(Self::as_str);

        if src.as_deref() != Some(src_lang.as_str()) {
            return Err(ProviderError::unexpected("source language mismatch"));
        }

        if src.as_deref() == Some("auto") {
            if let Some(detected) = parsed.get(0).and_then(|v| v.get(2)).and_then(Self::as_str) {
                if self.langs.src_languages.contains(&detected) {
                    src = Some(detected);
                }
            }
        }

        let dest = parsed
            .get(1)
            .and_then(|v| v.as_array())
            .and_then(|a| a.last())
            .and_then(|v| v.get(2))
            .and_then(Self::as_str);
        if dest.as_deref() != Some(dest_lang.as_str()) {
            return Err(ProviderError::unexpected("destination language mismatch"));
        }

        let origin_pronunciation = parsed.get(0).and_then(|v| v.get(0)).and_then(Self::as_str);
        let pronunciation = parsed
            .get(1)
            .and_then(|v| v.get(0))
            .and_then(|v| v.get(0))
            .and_then(|v| v.get(1))
            .and_then(Self::as_str);

        let mistake = parsed
            .get(0)
            .and_then(|v| v.get(1))
            .and_then(|v| v.get(0))
            .and_then(|v| v.get(0))
            .and_then(|v| v.get(1))
            .and_then(Self::as_str)
            .map(|m| m.replace("<em>", "<b>").replace("</em>", "</b>"));

        Ok(Translation {
            text: translated,
            original: request,
            detected: src,
            mistakes: mistake.map(|markup| TranslationMistake {
                text: Self::strip_html_tags(&markup),
                markup,
            }),
            pronunciation: TranslationPronunciation {
                src: origin_pronunciation,
                dest: pronunciation,
            },
        })
    }

    async fn speech(&mut self, text: &str, language: &str) -> ProviderResult<PathBuf> {
        let lang = {
            let codes = self.langs.denormalize(&[language]);
            codes[0].clone()
        };

        let tokens = Self::tts_tokens(text);
        if tokens.is_empty() {
            return Err(ProviderError::new("No text to send to TTS API"));
        }

        let mut audio = Vec::new();
        for token in tokens {
            let body = Self::package_tts_rpc(&token, &lang);
            let (status, response) = self
                .http
                .post_raw_body(
                    "https://translate.google.com/_/TranslateWebserverUi/data/batchexecute",
                    body.as_bytes(),
                    "application/x-www-form-urlencoded;charset=utf-8",
                    TTS_HEADERS,
                )
                .await
                .map_err(request_err)?;

            if status >= 400 {
                return Err(ProviderError::new(format!("Text-to-Speech request failed ({status})")));
            }

            let line = String::from_utf8_lossy(&response).into_owned();
            let chunk = Self::extract_audio(&line).ok_or_else(|| ProviderError::new("no audio in TTS response"))?;
            audio.extend(chunk);
        }

        // Python returns a named temporary file and the window plays it by
        // URI; the helper creates it mode-0600 and the caller deletes it
        // after playback.
        let path = dialect_session::temp_audio_file(&audio).map_err(|e| ProviderError::new(e.to_string()))?;
        Ok(path)
    }
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut lookup = [255u8; 256];
    for (i, b) in TABLE.iter().enumerate() {
        lookup[*b as usize] = i as u8;
    }
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0;
    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        let value = lookup[byte as usize];
        if value == 255 {
            continue;
        }
        buffer = (buffer << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_audio_matches_batchexecute_response_shape() {
        let line = r#"[["wrb.fr","jQ1olc","[\"SGVsbG8=\"]","generic"],["di",1]]"#;
        let audio = GoogleProvider::extract_audio(line).expect("audio extracted");
        assert_eq!(audio, b"Hello");
        assert!(GoogleProvider::extract_audio("no audio here").is_none());
    }
}
