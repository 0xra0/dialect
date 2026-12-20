// Copyright 2023 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/modules/yandex.py`.
//!
//! Yandex publishes its language list inside the web page as
//! `TRANSLATOR_LANGS: {...},\n` together with a `DIALECTS: [...],\n` list;
//! dialects are valid targets but not valid sources.

use crate::base::*;
use crate::settings::ProviderSettings;
use dialect_session::{Http, ProviderError};

const HEADERS: &[(&str, &str)] = &[(
    "User-Agent",
    "ru.yandex.translate/21.15.4.21402814 (Xiaomi Redmi K20 Pro; Android 11)",
)];
const CHARS_LIMIT: i64 = 10000;

pub struct YandexProvider {
    http: Http,
    settings: ProviderSettings,
    langs: LangRegistry,
    history: Vec<Translation>,
    uuid: String,
}

impl YandexProvider {
    pub fn new() -> Self {
        Self {
            http: Http::new(),
            settings: ProviderSettings::new("yandex", ProviderDefaults::new(&[("instance_url", ""), ("api_key", "")])),
            langs: LangRegistry::new(),
            history: Vec::new(),
            uuid: glib::uuid_string_random().replace('-', ""),
        }
    }

    fn translate_url(&self) -> String {
        Self::format_url(
            "translate.yandex.net",
            "/api/v1/tr.json/translate",
            &[("id", &format!("{}-0-0", self.uuid)), ("srv", "android")],
            false,
        )
    }
}

impl Default for YandexProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureHelpers for YandexProvider {}

impl Provider for YandexProvider {
    fn name(&self) -> &'static str {
        "yandex"
    }
    fn prettyname(&self) -> &'static str {
        "Yandex"
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::TRANSLATION
    }
    fn features(&self) -> Features {
        Features::DETECTION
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
        let url = Self::format_url("translate.yandex.com", "/", &[], false);
        let (_, body) = self.http.get_raw(&url, &[]).await.map_err(request_err)?;
        if body.is_empty() {
            return Err(ProviderError::unexpected("Could not get HTML from yandex.com"));
        }

        let text = String::from_utf8_lossy(&body).into_owned();
        let languages_json = find_group(&text, r"TRANSLATOR_LANGS: (.*?),\n")
            .ok_or_else(|| ProviderError::unexpected("Failed parsing HTML from yandex.com"))?;
        let dialects_json = find_group(&text, r"DIALECTS: (.*?),\n")
            .ok_or_else(|| ProviderError::unexpected("Failed parsing HTML from yandex.com"))?;

        let languages: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&languages_json)
            .map_err(|_| ProviderError::unexpected("Failed parsing HTML from yandex.com"))?;
        let dialects: Vec<String> = serde_json::from_str(&dialects_json)
            .map_err(|_| ProviderError::unexpected("Failed parsing HTML from yandex.com"))?;

        for (code, name) in languages {
            let name = name.as_str().map(str::to_string);
            let normalized = self.normalize_lang_code(&code);
            self.langs
                .add_lang(&code, normalized, name.as_deref(), !dialects.contains(&code), true, false);
        }
        Ok(())
    }

    async fn translate(&mut self, request: TranslationRequest) -> ProviderResult<Translation> {
        let codes = self.langs.denormalize(&[&request.src, &request.dest]);
        let (src, dest) = (codes[0].clone(), codes[1].clone());

        let lang = if src == "auto" { dest.clone() } else { format!("{src}-{dest}") };
        let data = serde_json::json!({ "lang": lang, "text": request.text });

        let (_, response) = self
            .http
            .send_json("POST", &self.translate_url(), Some(&data), HEADERS, true)
            .await
            .map_err(request_err)?;

        if response.get("code").and_then(|v| v.as_i64()) != Some(200) {
            let message = response
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            return Err(ProviderError::new(message));
        }

        let detected = response
            .get("lang")
            .and_then(|v| v.as_str())
            .and_then(|lang| lang.split('-').next())
            .map(str::to_string);
        let text = response
            .get("text")
            .and_then(|v| v.get(0))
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

fn find_group(text: &str, pattern: &str) -> Option<String> {
    let re = fancy_regex::Regex::new(pattern).ok()?;
    let caps = re.captures(text).ok()??;
    caps.get(1).map(|m| m.as_str().to_string())
}
