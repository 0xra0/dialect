// Copyright 2025 Mufeed Ali
// Copyright 2025 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/modules/kagi.py`.
//!
//! Kagi authenticates with a session token passed as a query parameter, not a
//! header, and reports auth failures either as an `error` string or an HTTP
//! 401/403.

use crate::base::*;
use crate::settings::ProviderSettings;
use dialect_session::{Http, ProviderError};

const API_URL: &str = "translate.kagi.com/api";
const CHARS_LIMIT: i64 = 20000;
const HEADERS: &[(&str, &str)] = &[("Content-Type", "application/json")];

pub struct KagiProvider {
    http: Http,
    settings: ProviderSettings,
    langs: LangRegistry,
    history: Vec<Translation>,
}

impl KagiProvider {
    pub fn new() -> Self {
        let mut defaults = ProviderDefaults::new(&[("instance_url", ""), ("api_key", "")]);
        defaults.src_langs = vec!["en".into(), "fr".into(), "es".into(), "de".into(), "ja".into(), "zh".into()];
        defaults.dest_langs = vec!["fr".into(), "es".into(), "de".into(), "en".into(), "ja".into(), "zh".into()];
        Self {
            http: Http::new(),
            settings: ProviderSettings::new("kagi", defaults),
            langs: LangRegistry::new(),
            history: Vec::new(),
        }
    }

    fn url(&self, path: &str, token: &str) -> String {
        Self::format_url(API_URL, path, &[("token", token)], false)
    }

    fn check_known_errors(status: u32, data: &serde_json::Value) -> ProviderResult<()> {
        if data.is_null() {
            return Err(ProviderError::unexpected("Response is empty"));
        }

        if let Some(error) = data.get("error") {
            let message = error.as_str().map(str::to_string).unwrap_or_else(|| error.to_string());
            let lower = message.to_lowercase();
            if ["token", "unauthorized", "authentication"]
                .iter()
                .any(|keyword| lower.contains(keyword))
            {
                return Err(ProviderError::ApiKeyRequired(format!("Invalid session token: {message}")));
            }
            return Err(ProviderError::unexpected(message));
        }

        match status {
            401 => Err(ProviderError::ApiKeyRequired("Unauthorized - invalid session token".into())),
            403 => Err(ProviderError::ApiKeyRequired("Forbidden - session token required".into())),
            200 => Ok(()),
            other => Err(ProviderError::unexpected(format!("HTTP {other} error"))),
        }
    }
}

impl Default for KagiProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureHelpers for KagiProvider {}

impl Provider for KagiProvider {
    fn name(&self) -> &'static str {
        "kagi"
    }
    fn prettyname(&self) -> &'static str {
        "Kagi Translate"
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::TRANSLATION
    }
    fn features(&self) -> Features {
        Features::DETECTION | Features::API_KEY | Features::API_KEY_REQUIRED
    }
    fn lang_comp(&self) -> LangComparison {
        LangComparison::Deep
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

    async fn validate_api_key(&mut self, key: &str) -> ProviderResult<bool> {
        let url = self.url("/auth", key);
        // Python returns False on request errors here, so a transport failure
        // means "not valid" rather than an error.
        let Ok((status, response)) = self.http.send_json("GET", &url, None, HEADERS, false).await else {
            return Ok(false);
        };
        if Self::check_known_errors(status, &response).is_err() {
            return Ok(false);
        }
        Ok(response.get("loggedIn").and_then(|v| v.as_bool()) == Some(true))
    }

    async fn init_trans(&mut self) -> ProviderResult<()> {
        let key = self.api_key();
        let url = self.url("/list-languages", &key);
        let (status, languages) = self
            .http
            .send_json("GET", &url, None, HEADERS, false)
            .await
            .map_err(request_err)?;
        Self::check_known_errors(status, &languages)?;

        let Some(list) = languages.as_array() else {
            return Ok(());
        };
        for lang in list {
            let code = lang.get("language").and_then(|v| v.as_str()).unwrap_or_default().to_lowercase();
            if code.is_empty() {
                continue;
            }
            let name = lang.get("name").and_then(|v| v.as_str());
            let normalized = self.normalize_lang_code(&code);
            self.langs.add_lang(&code, normalized, name, true, true, false);
        }
        Ok(())
    }

    async fn translate(&mut self, request: TranslationRequest) -> ProviderResult<Translation> {
        let codes = self.langs.denormalize(&[&request.src, &request.dest]);
        let (src, dest) = (codes[0].clone(), codes[1].clone());

        let data = serde_json::json!({
            "text": request.text,
            "source_lang": if src == "auto" { "auto".to_string() } else { src },
            "target_lang": dest,
            "skip_definition": true,
        });

        let key = self.api_key();
        let url = self.url("/translate", &key);
        let (status, response) = self
            .http
            .send_json("POST", &url, Some(&data), HEADERS, false)
            .await
            .map_err(request_err)?;
        Self::check_known_errors(status, &response)?;

        let detected = response
            .get("detected_language")
            .and_then(|d| d.get("iso"))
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
            mistakes: None,
            pronunciation: TranslationPronunciation::default(),
        })
    }
}
