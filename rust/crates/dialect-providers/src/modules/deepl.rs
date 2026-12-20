// Copyright 2024 Mufeed Ali
// Copyright 2024 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/modules/deepl.py`.
//!
//! DeepL routes free keys (suffix `:fx`) to a different host; the API host is
//! resolved from the key each time rather than cached, so changing the key in
//! preferences takes effect without a restart.

use crate::base::*;
use crate::settings::ProviderSettings;
use dialect_session::{Http, ProviderError};

const API_V: &str = "v2";
const API_FREE: &str = "api-free.deepl.com";
const API_PRO: &str = "api.deepl.com";
const CHARS_LIMIT: i64 = 5000;

pub struct DeepLProvider {
    http: Http,
    settings: ProviderSettings,
    langs: LangRegistry,
    history: Vec<Translation>,
}

impl DeepLProvider {
    pub fn new() -> Self {
        let mut http = Http::new();
        http.retry_errors = vec![429];
        let mut defaults = ProviderDefaults::new(&[("instance_url", ""), ("api_key", "")]);
        defaults.dest_langs = vec!["fr".into(), "es".into(), "de".into(), "en-US".into()];
        Self {
            http,
            settings: ProviderSettings::new("deepl", defaults),
            langs: LangRegistry::new(),
            history: Vec::new(),
        }
    }

    /// `__get_api_url`: free keys end in `:fx`.
    fn api_url_for(key: &str) -> &'static str {
        if key.ends_with(":fx") {
            API_FREE
        } else {
            API_PRO
        }
    }

    fn api_url(&self) -> &'static str {
        Self::api_url_for(&self.api_key())
    }

    fn url(&self, path: &str, params: &[(&str, &str)]) -> String {
        Self::format_url(self.api_url(), path, params, false)
    }

    fn auth_headers(key: &str) -> Vec<(String, String)> {
        vec![("Authorization".to_string(), format!("DeepL-Auth-Key {key}"))]
    }

    fn check_known_errors(status: u32, data: &serde_json::Value, api_key_empty: bool) -> ProviderResult<()> {
        let message = data
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or_default()
            .to_string();

        match status {
            403 => {
                return Err(if api_key_empty {
                    ProviderError::ApiKeyRequired(message)
                } else {
                    ProviderError::ApiKeyInvalid(message)
                })
            }
            456 => return Err(ProviderError::ServiceLimitReached(message)),
            429 => return Err(ProviderError::unexpected("Too many requests!")),
            _ => {}
        }

        if status != 200 {
            return Err(ProviderError::unexpected(message));
        }
        if data.is_null() {
            return Err(ProviderError::unexpected("Response is empty!"));
        }
        Ok(())
    }
}

impl Default for DeepLProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureHelpers for DeepLProvider {}

impl Provider for DeepLProvider {
    fn name(&self) -> &'static str {
        "deepl"
    }
    fn prettyname(&self) -> &'static str {
        "DeepL"
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::TRANSLATION
    }
    fn features(&self) -> Features {
        Features::DETECTION | Features::API_KEY | Features::API_KEY_REQUIRED | Features::API_KEY_USAGE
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

    async fn init_trans(&mut self) -> ProviderResult<()> {
        let key = self.api_key();
        let auth = Self::auth_headers(&key);
        let headers: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();

        let src_url = self.url(&format!("/{API_V}/languages"), &[("type", "source")]);
        let dest_url = self.url(&format!("/{API_V}/languages"), &[("type", "target")]);

        let (src_status, src_langs) = self.http.send_json("GET", &src_url, None, &headers, false).await.map_err(request_err)?;
        Self::check_known_errors(src_status, &src_langs, key.is_empty())?;
        let (dest_status, dest_langs) = self
            .http
            .send_json("GET", &dest_url, None, &headers, false)
            .await
            .map_err(request_err)?;
        Self::check_known_errors(dest_status, &dest_langs, key.is_empty())?;

        let (Some(src_list), Some(_dest_list)) = (src_langs.as_array(), dest_langs.as_array()) else {
            return Ok(());
        };

        for lang in src_list {
            let code = lang.get("language").and_then(|v| v.as_str()).unwrap_or_default();
            let name = lang.get("name").and_then(|v| v.as_str());
            let normalized = self.normalize_lang_code(code);
            self.langs.add_lang(code, normalized, name, true, false, false);
        }
        // NOTE: faithful to the Python original, which iterates `src_langs`
        // again here rather than `dest_langs`. Changing it would change which
        // destination languages the app offers.
        for lang in src_list {
            let code = lang.get("language").and_then(|v| v.as_str()).unwrap_or_default();
            let name = lang.get("name").and_then(|v| v.as_str());
            let normalized = self.normalize_lang_code(code);
            self.langs.add_lang(code, normalized, name, false, true, false);
        }
        Ok(())
    }

    async fn validate_api_key(&mut self, key: &str) -> ProviderResult<bool> {
        let url = Self::format_url(
            Self::api_url_for(key),
            &format!("/{API_V}/languages"),
            &[("type", "source")],
            false,
        );
        let auth = Self::auth_headers(key);
        let headers: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();

        match self.http.send_json("GET", &url, None, &headers, false).await {
            Ok((status, data)) => Ok(Self::check_known_errors(status, &data, key.is_empty()).is_ok()),
            Err(_) => Ok(false),
        }
    }

    async fn translate(&mut self, request: TranslationRequest) -> ProviderResult<Translation> {
        let codes = self.langs.denormalize(&[&request.src, &request.dest]);
        let (src, dest) = (codes[0].clone(), codes[1].clone());

        let mut data = serde_json::json!({
            "text": [request.text],
            "target_lang": dest,
        });
        if src != "auto" {
            data["source_lang"] = serde_json::Value::String(src);
        }

        let key = self.api_key();
        let auth = Self::auth_headers(&key);
        let headers: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();

        let url = self.url(&format!("/{API_V}/translate"), &[]);
        let (status, response) = self
            .http
            .send_json("POST", &url, Some(&data), &headers, false)
            .await
            .map_err(request_err)?;
        Self::check_known_errors(status, &response, key.is_empty())?;

        let translation = response
            .get("translations")
            .and_then(|t| t.get(0))
            .ok_or_else(|| ProviderError::unexpected("Failed reading the translation data"))?;
        let detected = translation
            .get("detected_source_language")
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let text = translation
            .get("text")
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

    async fn api_char_usage(&mut self) -> ProviderResult<(i64, i64)> {
        let key = self.api_key();
        let auth = Self::auth_headers(&key);
        let headers: Vec<(&str, &str)> = auth.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let url = self.url(&format!("/{API_V}/usage"), &[]);

        let (status, response) = self
            .http
            .send_json("GET", &url, None, &headers, false)
            .await
            .map_err(request_err)?;
        Self::check_known_errors(status, &response, key.is_empty())?;

        let usage = response
            .get("character_count")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| ProviderError::unexpected("Failed reading API usage"))?;
        let limit = response
            .get("character_limit")
            .and_then(|v| v.as_i64())
            .ok_or_else(|| ProviderError::unexpected("Failed reading API usage"))?;
        Ok((usage, limit))
    }
}
