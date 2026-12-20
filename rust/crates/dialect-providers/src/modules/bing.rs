// Copyright 2023 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/modules/bing.py`.
//!
//! Bing has no API; the provider scrapes the web UI for its abuse-prevention
//! token, IG, IID and language list, then posts form data to `ttranslatev3`.
//! Parsing uses `scraper` plus the same regexes as the Python code.

use scraper::{Html, Selector};

use crate::base::*;
use crate::settings::ProviderSettings;
use dialect_session::{Http, ProviderError};

const HEADERS: &[(&str, &str)] = &[
    ("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)"),
    ("Accept", "*/*"),
];
const CHARS_LIMIT: i64 = 1000;

pub struct BingProvider {
    http: Http,
    settings: ProviderSettings,
    langs: LangRegistry,
    history: Vec<Translation>,
    key: String,
    token: String,
    ig: String,
    iid: String,
    count: u32,
}

impl BingProvider {
    pub fn new() -> Self {
        Self {
            http: Http::new(),
            settings: ProviderSettings::new("bing", ProviderDefaults::new(&[("instance_url", ""), ("api_key", "")])),
            langs: LangRegistry::new(),
            history: Vec::new(),
            key: String::new(),
            token: String::new(),
            ig: String::new(),
            iid: String::new(),
            count: 1,
        }
    }

    fn html_url() -> String {
        Self::format_url("www.bing.com", "/translator", &[], false)
    }

    fn translate_url(&self) -> String {
        Self::format_url(
            "www.bing.com",
            "/ttranslatev3",
            &[
                ("isVertical", "1"),
                ("", ""),
                ("IG", &self.ig),
                ("IID", &format!("{}.{}", self.iid, self.count)),
            ],
            false,
        )
    }

    fn check_known_errors(data: &serde_json::Value) -> ProviderResult<()> {
        if data.is_null() {
            return Err(ProviderError::unexpected("Response is empty!"));
        }
        if let Some(error) = data.get("errorMessage") {
            let message = error.as_str().map(str::to_string).unwrap_or_else(|| error.to_string());
            return Err(ProviderError::new(message));
        }
        Ok(())
    }
}

impl Default for BingProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureHelpers for BingProvider {}

impl Provider for BingProvider {
    fn name(&self) -> &'static str {
        "bing"
    }
    fn prettyname(&self) -> &'static str {
        "Bing"
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::TRANSLATION
    }
    fn features(&self) -> Features {
        Features::DETECTION | Features::PRONUNCIATION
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
        let (_, body) = self
            .http
            .get_raw(&Self::html_url(), HEADERS)
            .await
            .map_err(request_err)?;
        if body.is_empty() {
            return Err(ProviderError::unexpected("Could not get HTML from bing.com"));
        }

        let text = String::from_utf8_lossy(&body).into_owned();
        let document = Html::parse_document(&text);

        // Languages: `optgroup#t_tgtAllLang > option[value]`.
        if let Ok(selector) = Selector::parse("optgroup#t_tgtAllLang option") {
            for option in document.select(&selector) {
                let Some(value) = option.value().attr("value") else { continue };
                let name = option.text().next().unwrap_or_default().to_string();
                let normalized = self.normalize_lang_code(value);
                self.langs.add_lang(value, normalized, Some(&name), true, true, false);
            }
        }

        // IID: `div#rich_tta[data-iid]`.
        if let Ok(selector) = Selector::parse("div#rich_tta") {
            if let Some(node) = document.select(&selector).next() {
                if let Some(iid) = node.value().attr("data-iid") {
                    self.iid = iid.to_string();
                }
            }
        }

        let params = find_group(&text, r"var params_AbusePreventionHelper = \[(.*?)\];")
            .ok_or_else(|| ProviderError::unexpected("Failed parsing HTML from bing.com"))?
            .replace('"', "");
        let mut abuse = params.split(',');
        self.key = abuse.next().unwrap_or_default().to_string();
        self.token = abuse.next().unwrap_or_default().to_string();

        self.ig = find_group(&text, "IG:\"(.*?)\",")
            .ok_or_else(|| ProviderError::unexpected("Failed parsing HTML from bing.com"))?;

        Ok(())
    }

    async fn translate(&mut self, request: TranslationRequest) -> ProviderResult<Translation> {
        let codes = self.langs.denormalize(&[&request.src, &request.dest]);
        let (src, dest) = (codes[0].clone(), codes[1].clone());
        self.count += 1;

        let data = serde_json::json!({
            "fromLang": if src == "auto" { "auto-detect".to_string() } else { src },
            "text": request.text,
            "to": dest,
            "token": self.token,
            "key": self.key,
        });

        let (_, response) = self
            .http
            .send_json("POST", &self.translate_url(), Some(&data), HEADERS, true)
            .await
            .map_err(request_err)?;
        Self::check_known_errors(&response)?;

        let first = response
            .get(0)
            .filter(|v| v.get("translations").is_some())
            .ok_or_else(|| ProviderError::unexpected("Unexpected translation response"))?;

        let detected = first
            .get("detectedLanguage")
            .and_then(|d| d.get("language"))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let pronunciation = first
            .get("translations")
            .and_then(|t| t.get(0))
            .and_then(|t| t.get("transliteration"))
            .and_then(|t| t.get("text"))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let text = first
            .get("translations")
            .and_then(|t| t.get(0))
            .and_then(|t| t.get("text"))
            .and_then(|v| v.as_str())
            .ok_or_else(|| ProviderError::unexpected("Unexpected translation response"))?
            .to_string();

        Ok(Translation {
            text,
            original: request,
            detected,
            mistakes: None,
            pronunciation: TranslationPronunciation { src: None, dest: pronunciation },
        })
    }
}

/// First capture group of `pattern`, mirroring `re.findall(...)[0]`.
fn find_group(text: &str, pattern: &str) -> Option<String> {
    let re = fancy_regex::Regex::new(pattern).ok()?;
    let caps = re.captures(text).ok()??;
    caps.get(1).map(|m| m.as_str().to_string())
}
