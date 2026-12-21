// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/base.py`.
//!
//! The Python class hierarchy is `BaseProvider` → (`SoupProvider`,
//! `LocalProvider`) → concrete providers. Rust has no multiple inheritance,
//! so the shared HTTP helpers become a [`Http`] field on every provider and
//! the concrete providers implement a single [`Provider`] trait.

use std::collections::HashMap;

use crate::languages::{lang_alias, LANG_ALIASES};
use crate::settings::ProviderSettings;
use dialect_session::{ProviderError, RequestError};

pub const APP_ID: &str = env!("DIALECT_APP_ID");

/// `ProviderCapability` flag set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities(u8);

impl Capabilities {
    pub const TRANSLATION: Self = Self(1 << 0);
    pub const TTS: Self = Self(1 << 1);
    pub const DEFINITIONS: Self = Self(1 << 2);
    pub const NONE: Self = Self(0);

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl std::ops::BitOr for Capabilities {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// `ProviderFeature` flag set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Features(u64);

impl Features {
    pub const NONE: Self = Self(0);
    pub const INSTANCES: Self = Self(1 << 0);
    pub const API_KEY: Self = Self(1 << 1);
    pub const API_KEY_REQUIRED: Self = Self(1 << 2);
    pub const API_KEY_USAGE: Self = Self(1 << 3);
    pub const MODEL: Self = Self(1 << 4);
    pub const THINKING: Self = Self(1 << 5);
    pub const DETECTION: Self = Self(1 << 6);
    pub const MISTAKES: Self = Self(1 << 7);
    pub const PRONUNCIATION: Self = Self(1 << 8);
    pub const SUGGESTIONS: Self = Self(1 << 9);

    pub fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for Features {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

/// `ProviderLangModel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LangModel {
    #[default]
    Static,
    Dynamic,
}

/// `ProviderLangComparison`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LangComparison {
    #[default]
    Plain,
    Deep,
}

/// `TranslationRequest`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationRequest {
    pub text: String,
    pub src: String,
    pub dest: String,
}

impl TranslationRequest {
    pub fn new(text: impl Into<String>, src: impl Into<String>, dest: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            src: src.into(),
            dest: dest.into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranslationMistake {
    pub markup: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranslationPronunciation {
    pub src: Option<String>,
    pub dest: Option<String>,
}

/// `Translation`.
#[derive(Debug, Clone)]
pub struct Translation {
    pub text: String,
    pub original: TranslationRequest,
    pub detected: Option<String>,
    pub mistakes: Option<TranslationMistake>,
    pub pronunciation: TranslationPronunciation,
}

/// Per-provider defaults, equivalent of the `ProviderDefaults` TypedDict.
#[derive(Debug, Clone)]
pub struct ProviderDefaults {
    pub instance_url: String,
    pub api_key: String,
    pub model: String,
    pub src_langs: Vec<String>,
    pub dest_langs: Vec<String>,
}

impl Default for ProviderDefaults {
    fn default() -> Self {
        Self {
            instance_url: String::new(),
            api_key: String::new(),
            model: String::new(),
            src_langs: vec!["en".into(), "fr".into(), "es".into(), "de".into()],
            dest_langs: vec!["fr".into(), "es".into(), "de".into(), "en".into()],
        }
    }
}

impl ProviderDefaults {
    pub fn new(defaults: &[(&str, &str)]) -> Self {
        let mut out = Self::default();
        for (key, value) in defaults {
            match *key {
                "instance_url" => out.instance_url = value.to_string(),
                "api_key" => out.api_key = value.to_string(),
                "model" => out.model = value.to_string(),
                _ => {}
            }
        }
        out
    }
}

/// Result alias used by every provider method.
pub type ProviderResult<T> = Result<T, ProviderError>;

/// The methods a concrete provider implements.
///
/// Default implementations mirror the Python base class: methods that raise
/// `NotImplementedError` there instead return an explicit error here, and
/// helpers such as `validate_model` default to `true`.
#[allow(async_fn_in_trait)]
pub trait Provider {
    /// Module name used in settings, e.g. `"strata"`.
    fn name(&self) -> &'static str;
    /// Name shown in the UI.
    fn prettyname(&self) -> &'static str;
    fn capabilities(&self) -> Capabilities;
    fn features(&self) -> Features {
        Features::NONE
    }
    fn lang_model(&self) -> LangModel {
        LangModel::Static
    }
    fn lang_comp(&self) -> LangComparison {
        LangComparison::Plain
    }
    /// Languages with a code that differs from Dialect's, for denormalization.
    fn lang_aliases(&self) -> HashMap<String, String> {
        HashMap::new()
    }

    fn src_languages(&self) -> &[String];
    fn dest_languages(&self) -> &[String];

    fn settings(&self) -> &ProviderSettings;

    /// The provider's language bookkeeping. Used by the default accessors
    /// below so concrete providers do not re-implement them.
    fn langs(&self) -> &LangRegistry;

    /// `BaseProvider.instance_url`.
    fn instance_url(&self) -> String {
        self.settings().instance_url()
    }
    /// `BaseProvider.api_key`.
    fn api_key(&self) -> String {
        self.settings().api_key()
    }
    /// `BaseProvider.model`.
    fn model(&self) -> String {
        self.settings().model()
    }
    /// `BaseProvider.denormalize_lang`.
    fn denormalize_lang(&self, codes: &[&str]) -> Vec<String> {
        self.langs().denormalize(codes)
    }
    /// `BaseProvider.get_lang_name`.
    fn get_lang_name_default(&self, code: &str) -> String {
        self.langs().get_lang_name(code)
    }

    fn chars_limit(&self) -> i64 {
        -1
    }

    fn history(&self) -> &[Translation];
    fn history_mut(&mut self) -> &mut Vec<Translation>;

    async fn init_trans(&mut self) -> ProviderResult<()> {
        Err(ProviderError::new("Translation is not implemented for this provider"))
    }
    async fn init_tts(&mut self) -> ProviderResult<()> {
        Err(ProviderError::new("Text-to-speech is not implemented for this provider"))
    }
    async fn translate(&mut self, request: TranslationRequest) -> ProviderResult<Translation>;
    async fn speech(&mut self, text: &str, language: &str) -> ProviderResult<std::path::PathBuf> {
        let _ = (text, language);
        Err(ProviderError::new("Speech is not implemented for this provider"))
    }
    async fn suggest(&mut self, text: &str, src: &str, dest: &str, suggestion: &str) -> ProviderResult<bool> {
        let _ = (text, src, dest, suggestion);
        Err(ProviderError::new("Suggestions are not supported by this provider"))
    }
    async fn api_char_usage(&mut self) -> ProviderResult<(i64, i64)> {
        Err(ProviderError::new("API usage is not supported by this provider"))
    }
    async fn validate_instance(&mut self, url: &str) -> ProviderResult<bool> {
        let _ = url;
        Err(ProviderError::new("Instance validation is not supported by this provider"))
    }
    async fn validate_api_key(&mut self, key: &str) -> ProviderResult<bool> {
        let _ = key;
        Err(ProviderError::new("API key validation is not supported by this provider"))
    }
    async fn validate_model(&mut self, model: &str) -> ProviderResult<bool> {
        let _ = model;
        Ok(true)
    }
    fn dest_langs_for(&self, code: &str) -> Vec<String> {
        let _ = code;
        Vec::new()
    }
}

// ---------------------------------------------------------------------------
// Helpers shared by every provider — the non-async half of `BaseProvider`.
// ---------------------------------------------------------------------------

/// Feature helper accessors, mirroring the `supports_*` properties.
pub trait FeatureHelpers: Provider {
    fn supports_instances(&self) -> bool {
        self.features().contains(Features::INSTANCES)
    }
    fn supports_api_key(&self) -> bool {
        self.features().contains(Features::API_KEY) || self.features().contains(Features::API_KEY_REQUIRED)
    }
    fn api_key_required(&self) -> bool {
        self.features().contains(Features::API_KEY_REQUIRED)
    }
    fn supports_api_usage(&self) -> bool {
        self.features().contains(Features::API_KEY_USAGE)
    }
    fn supports_model(&self) -> bool {
        self.features().contains(Features::MODEL)
    }
    fn supports_thinking(&self) -> bool {
        self.features().contains(Features::THINKING)
    }
    fn supports_detection(&self) -> bool {
        self.features().contains(Features::DETECTION)
    }
    fn supports_mistakes(&self) -> bool {
        self.features().contains(Features::MISTAKES)
    }
    fn supports_pronunciation(&self) -> bool {
        self.features().contains(Features::PRONUNCIATION)
    }
    fn supports_suggestions(&self) -> bool {
        self.features().contains(Features::SUGGESTIONS)
    }

    /// `BaseProvider.cmp_langs`.
    fn cmp_langs(&self, a: &str, b: &str) -> bool {
        if a == b {
            return true;
        }
        if self.lang_comp() == LangComparison::Plain {
            return false;
        }
        let abase = a.split('-').next().unwrap_or(a);
        let bbase = b.split('-').next().unwrap_or(b);
        abase == bbase
    }

    /// `BaseProvider.normalize_lang_code`.
    fn normalize_lang_code(&self, code: &str) -> String {
        let mut code = code.replace('_', "-").to_lowercase();
        let mut parts: Vec<String> = code.split('-').map(str::to_string).collect();
        if parts.len() == 2 {
            match parts[1].len() {
                4 => parts[1] = capitalize(&parts[1]),
                2 => parts[1] = parts[1].to_uppercase(),
                _ => {}
            }
            code = parts.join("-");
        }
        let aliases = self.lang_aliases();
        if let Some(v) = aliases.get(&code) {
            return v.clone();
        }
        if let Some(v) = lang_alias(&code) {
            return v.to_string();
        }
        code
    }

    /// `BaseProvider.format_url`.
    fn format_url(url: &str, path: &str, params: &[(&str, &str)], http: bool) -> String {
        let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
        let protocol = if url.starts_with("localhost:") || http { "http://" } else { "https://" };
        let mut query = params
            .iter()
            .map(|(k, v)| format!("{}={}", urlencode(k), urlencode(v)))
            .collect::<Vec<_>>()
            .join("&");
        if !query.is_empty() {
            query = format!("?{query}");
        }
        format!("{protocol}{url}{path}{query}")
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Bookkeeping half of `BaseProvider`: language registration, aliases and
/// recent-language settings. Embedded in every provider struct.
pub struct LangRegistry {
    pub src_languages: Vec<String>,
    pub dest_languages: Vec<String>,
    pub tts_languages: Vec<String>,
    nonstandard_langs: HashMap<String, String>,
    pub languages_names: HashMap<String, String>,
}

impl LangRegistry {
    pub fn new() -> Self {
        Self {
            src_languages: Vec::new(),
            dest_languages: Vec::new(),
            tts_languages: Vec::new(),
            nonstandard_langs: HashMap::new(),
            languages_names: HashMap::new(),
        }
    }

    /// `BaseProvider.add_lang`.
    ///
    /// The caller passes the normalized code (from
    /// [`FeatureHelpers::normalize_lang_code`]) so this can be called while
    /// the owning provider is mutably borrowed.
    pub fn add_lang(
        &mut self,
        original_code: &str,
        code: String,
        name: Option<&str>,
        trans_src: bool,
        trans_dest: bool,
        tts: bool,
    ) {
        if trans_src {
            self.src_languages.push(code.clone());
        }
        if trans_dest {
            self.dest_languages.push(code.clone());
        }
        if tts {
            self.tts_languages.push(code.clone());
        }
        if code != original_code && !self.nonstandard_langs.contains_key(&code) {
            self.nonstandard_langs.insert(code.clone(), original_code.to_string());
        }
        if let Some(name) = name {
            self.languages_names.entry(code).or_insert_with(|| name.to_string());
        }
    }

    /// `BaseProvider.denormalize_lang`.
    pub fn denormalize(&self, codes: &[&str]) -> Vec<String> {
        codes
            .iter()
            .map(|c| self.nonstandard_langs.get(*c).cloned().unwrap_or_else(|| (*c).to_string()))
            .collect()
    }

    /// `BaseProvider.get_lang_name`.
    pub fn get_lang_name(&self, code: &str) -> String {
        if let Some(name) = crate::languages::lang_name(code) {
            return name.to_string();
        }
        self.languages_names.get(code).cloned().unwrap_or_else(|| code.to_string())
    }
}

impl Default for LangRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert a transport error into the provider error the UI expects.
pub fn request_err(err: RequestError) -> ProviderError {
    ProviderError::from(err)
}

/// Re-export so provider modules can use a single import for the HTTP helper.
pub use dialect_session::Http as HttpHelper;

// Keep the base module's compile-time check of alias table shape.
const _: () = assert!(!LANG_ALIASES.is_empty());
