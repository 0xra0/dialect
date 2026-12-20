// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/modules/libretrans.py`.
//!
//! LibreTranslate exposes its instance capabilities through `/frontend/settings`;
//! the provider flips its own `features` and character limit from that
//! response at init time, so `chars_limit` is mutable here too.

use std::cell::Cell;

use crate::base::*;
use crate::settings::ProviderSettings;
use dialect_session::{Http, ProviderError};

pub struct LibreTranslateProvider {
    http: Http,
    settings: ProviderSettings,
    langs: LangRegistry,
    history: Vec<Translation>,
    features: Cell<Features>,
    chars_limit: Cell<i64>,
}

impl LibreTranslateProvider {
    pub fn new() -> Self {
        Self {
            http: Http::new(),
            settings: ProviderSettings::new(
                "libretranslate",
                ProviderDefaults::new(&[("instance_url", "lt.dialectapp.org"), ("api_key", "")]),
            ),
            langs: LangRegistry::new(),
            history: Vec::new(),
            features: Cell::new(Features::INSTANCES | Features::DETECTION),
            chars_limit: Cell::new(0),
        }
    }

    fn url(&self, path: &str) -> String {
        Self::format_url(&self.instance_url(), path, &[], false)
    }

    fn check_known_errors(data: &serde_json::Value) -> ProviderResult<()> {
        if data.is_null() {
            return Err(ProviderError::unexpected("Response is empty!"));
        }
        let Some(error) = data.get("error") else { return Ok(()) };
        let message = error.as_str().map(str::to_string).unwrap_or_else(|| error.to_string());
        Err(if message == "Please contact the server operator to obtain an API key" {
            ProviderError::ApiKeyRequired(message)
        } else if message == "Invalid API key" {
            ProviderError::ApiKeyInvalid(message)
        } else if message.contains("is not supported") {
            ProviderError::InvalidLangCode(message)
        } else if message.contains("exceeds text limit") {
            ProviderError::BatchSizeExceeded(message)
        } else if message.contains("exceeds character limit") {
            ProviderError::CharactersLimitExceeded(message)
        } else {
            ProviderError::unexpected(message)
        })
    }
}

impl Default for LibreTranslateProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureHelpers for LibreTranslateProvider {}

impl Provider for LibreTranslateProvider {
    fn name(&self) -> &'static str {
        "libretranslate"
    }
    fn prettyname(&self) -> &'static str {
        "LibreTranslate"
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::TRANSLATION
    }
    fn features(&self) -> Features {
        self.features.get()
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
        self.chars_limit.get()
    }
    fn history(&self) -> &[Translation] {
        &self.history
    }
    fn history_mut(&mut self) -> &mut Vec<Translation> {
        &mut self.history
    }

    async fn validate_instance(&mut self, url: &str) -> ProviderResult<bool> {
        let probe = Self::format_url(url, "/spec", &[], false);
        match self.http.get(&probe, &[]).await {
            Ok(value) => Ok(value
                .get("info")
                .and_then(|i| i.get("title"))
                .and_then(|t| t.as_str())
                == Some("LibreTranslate")),
            Err(_) => Ok(false),
        }
    }

    async fn validate_api_key(&mut self, key: &str) -> ProviderResult<bool> {
        let data = serde_json::json!({ "q": "hello", "api_key": key });
        let result = self
            .http
            .send_json("POST", &self.url("/detect"), Some(&data), &[], true)
            .await;

        match result {
            Ok((_, value)) => {
                if Self::check_known_errors(&value).is_err() {
                    return Ok(false);
                }
                Ok(value
                    .get(0)
                    .map(|v| v.get("confidence").is_some())
                    .unwrap_or(false))
            }
            Err(_) => Ok(false),
        }
    }

    async fn init_trans(&mut self) -> ProviderResult<()> {
        let languages = self.http.get(&self.url("/languages"), &[]).await.map_err(request_err)?;
        let settings = self
            .http
            .get(&self.url("/frontend/settings"), &[])
            .await
            .map_err(request_err)?;

        let list = languages
            .as_array()
            .ok_or_else(|| ProviderError::unexpected("invalid language list"))?;

        for lang in list {
            let code = lang.get("code").and_then(|v| v.as_str()).unwrap_or_default();
            let name = lang.get("name").and_then(|v| v.as_str());
            let normalized = self.normalize_lang_code(code);
            self.langs.add_lang(code, normalized, name, true, true, false);
        }

        // `features ^= FLAG` in Python flips the flag on; stay faithful.
        let mut features = self.features.get();
        let flag = |v: Option<&serde_json::Value>| v.and_then(|v| v.as_bool()).unwrap_or(false);
        if flag(settings.get("suggestions")) {
            features = features | Features::SUGGESTIONS;
        }
        if flag(settings.get("apiKeys")) {
            features = features | Features::API_KEY;
        }
        if flag(settings.get("keyRequired")) {
            features = features | Features::API_KEY_REQUIRED;
        }
        self.features.set(features);

        let limit = settings
            .get("charLimit")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        self.chars_limit.set(limit);

        Ok(())
    }

    async fn translate(&mut self, request: TranslationRequest) -> ProviderResult<Translation> {
        let codes = self.langs.denormalize(&[&request.src, &request.dest]);

        let mut data = serde_json::json!({
            "q": request.text,
            "source": codes[0],
            "target": codes[1],
        });
        let key = self.api_key();
        if !key.is_empty() && self.features.get().contains(Features::API_KEY) {
            data["api_key"] = serde_json::Value::String(key);
        }

        let response = self.http.post(&self.url("/translate"), &data, &[], false).await.map_err(request_err)?;

        let detected = response
            .get("detectedLanguage")
            .and_then(|d| d.get("language"))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let text = response
            .get("translatedText")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ProviderError::unexpected("Failed reading the translation data"))?
            .to_string();

        Ok(Translation {
            text,
            original: request,
            detected,
            mistakes: None,
            pronunciation: TranslationPronunciation::default(),
        })
    }

    async fn suggest(&mut self, text: &str, src: &str, dest: &str, suggestion: &str) -> ProviderResult<bool> {
        let codes = self.langs.denormalize(&[src, dest]);
        let mut data = serde_json::json!({
            "q": text,
            "source": codes[0],
            "target": codes[1],
            "s": suggestion,
        });
        let key = self.api_key();
        if !key.is_empty() && self.features.get().contains(Features::API_KEY) {
            data["api_key"] = serde_json::Value::String(key);
        }

        let (_, response) = self
            .http
            .send_json("POST", &self.url("/suggest"), Some(&data), &[], true)
            .await
            .map_err(request_err)?;
        Ok(response.get("success").and_then(|v| v.as_bool()).unwrap_or(false))
    }
}
