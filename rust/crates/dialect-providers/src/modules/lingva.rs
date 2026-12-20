// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/modules/lingva.py`.

use std::path::PathBuf;

use crate::base::*;
use crate::settings::ProviderSettings;
use dialect_session::{Http, ProviderError};

const CHARS_LIMIT: i64 = 5000;

pub struct LingvaProvider {
    http: Http,
    settings: ProviderSettings,
    langs: LangRegistry,
    history: Vec<Translation>,
}

impl LingvaProvider {
    pub fn new() -> Self {
        Self {
            http: Http::new(),
            settings: ProviderSettings::new(
                "lingva",
                ProviderDefaults::new(&[("instance_url", "lingva.dialectapp.org"), ("api_key", "")]),
            ),
            langs: LangRegistry::new(),
            history: Vec::new(),
        }
    }

    fn lang_url(&self) -> String {
        Self::format_url(&self.instance_url(), "/api/v1/languages/", &[], false)
    }

    fn translate_url(&self, src: &str, dest: &str, text: &str) -> String {
        Self::format_url(
            &self.instance_url(),
            &format!("/api/v1/{src}/{dest}/{text}"),
            &[],
            false,
        )
    }

    fn speech_url(&self, lang: &str, text: &str) -> String {
        Self::format_url(
            &self.instance_url(),
            &format!("/api/v1/audio/{lang}/{text}"),
            &[],
            false,
        )
    }

    fn check_known_errors(data: &serde_json::Value) -> ProviderResult<()> {
        if data.is_null() {
            return Err(ProviderError::unexpected("Response is empty!"));
        }
        if let Some(error) = data.get("error") {
            let message = error.as_str().map(str::to_string).unwrap_or_else(|| error.to_string());
            if message == "Invalid target language" || message == "Invalid source language" {
                return Err(ProviderError::InvalidLangCode(message));
            }
            return Err(ProviderError::unexpected(message));
        }
        Ok(())
    }

    /// Shared body of `init_trans` / `init_tts`.
    async fn init(&mut self) -> ProviderResult<()> {
        let response = self.http.get(&self.lang_url(), &[]).await.map_err(request_err)?;

        let languages = response
            .get("languages")
            .and_then(|v| v.as_array())
            .ok_or_else(|| ProviderError::unexpected("No langs found in server."))?;

        for lang in languages {
            let code = lang.get("code").and_then(|v| v.as_str()).unwrap_or_default();
            if code == "auto" {
                continue;
            }
            let name = lang.get("name").and_then(|v| v.as_str());
            let normalized = self.normalize_lang_code(code);
            self.langs.add_lang(code, normalized, name, true, true, true);
        }
        Ok(())
    }
}

impl Default for LingvaProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureHelpers for LingvaProvider {}

impl Provider for LingvaProvider {
    fn name(&self) -> &'static str {
        "lingva"
    }
    fn prettyname(&self) -> &'static str {
        "Lingva Translate"
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::TRANSLATION | Capabilities::TTS
    }
    fn features(&self) -> Features {
        Features::INSTANCES | Features::DETECTION | Features::MISTAKES | Features::PRONUNCIATION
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

    async fn validate_instance(&mut self, url: &str) -> ProviderResult<bool> {
        let probe = Self::format_url(url, "/api/v1/en/es/hello", &[], false);
        match self.http.get(&probe, &[]).await {
            Ok(value) => Ok(value.get("translation").is_some()),
            Err(_) => Ok(false),
        }
    }

    async fn init_trans(&mut self) -> ProviderResult<()> {
        self.init().await
    }

    async fn init_tts(&mut self) -> ProviderResult<()> {
        self.init().await
    }

    async fn translate(&mut self, request: TranslationRequest) -> ProviderResult<Translation> {
        let codes = self.langs.denormalize(&[&request.src, &request.dest]);
        let url = self.translate_url(&codes[0], &codes[1], &percent_encode(&request.text));

        let response = self.http.get(&url, &[]).await.map_err(request_err)?;
        Self::check_known_errors(&response)?;

        let info = response.get("info");
        let detected = info
            .and_then(|i| i.get("detectedSource"))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let typo = info.and_then(|i| i.get("typo")).and_then(|v| v.as_str());
        let src_pron = info
            .and_then(|i| i.get("pronunciation"))
            .and_then(|p| p.get("query"))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let dest_pron = info
            .and_then(|i| i.get("pronunciation"))
            .and_then(|p| p.get("translation"))
            .and_then(|v| v.as_str())
            .map(str::to_string);

        let text = response
            .get("translation")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ProviderError::unexpected("Failed reading the translation data"))?
            .to_string();

        Ok(Translation {
            text,
            original: request,
            detected,
            mistakes: typo.map(|t| TranslationMistake { markup: t.to_string(), text: t.to_string() }),
            pronunciation: TranslationPronunciation {
                src: src_pron,
                dest: dest_pron,
            },
        })
    }

    async fn speech(&mut self, text: &str, language: &str) -> ProviderResult<PathBuf> {
        let lang = self.langs.denormalize(&[language])[0].clone();
        let url = self.speech_url(&lang, &percent_encode(text));

        let response = self.http.get(&url, &[]).await.map_err(request_err)?;
        let audio = response
            .get("audio")
            .and_then(|v| v.as_array())
            .ok_or_else(|| ProviderError::unexpected("Failed reading the audio data"))?;

        let bytes: Vec<u8> = audio
            .iter()
            .filter_map(|v| v.as_u64().map(|n| n as u8))
            .collect();

        let path = dialect_session::temp_audio_file(&bytes).map_err(|e| ProviderError::new(e.to_string()))?;
        Ok(path)
    }
}

/// `urllib.parse.quote(text, safe="")`.
fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for b in text.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
