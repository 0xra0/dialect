// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Static dispatch over concrete providers.
//!
//! Python stores providers as classes in a dict and calls methods on
//! instances dynamically. Rust traits with `async fn` are not dyn-compatible,
//! and an enum keeps the call sites allocation-free while preserving the
//! "one object, uniform interface" contract the window relies on.
//!
//! Adding a provider means adding one variant and one line to the macro
//! invocation below; the registry in `modules` is the other place.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::base::*;
use crate::modules::bing::BingProvider;
use crate::modules::deepl::DeepLProvider;
use crate::modules::google::GoogleProvider;
use crate::modules::kagi::KagiProvider;
use crate::modules::libretrans::LibreTranslateProvider;
use crate::modules::lingva::LingvaProvider;
use crate::modules::strata::StrataProvider;
use crate::modules::yandex::YandexProvider;
use crate::settings::ProviderSettings;

/// Dispatch to the concrete provider. Every arm calls the same method so the
/// compile-time check for "a new variant was added but not handled" is exact.
macro_rules! delegate {
    ($self:ident, $($method:tt)*) => {
        match $self {
            Self::Google(inner) => inner.$($method)*,
            Self::Strata(inner) => inner.$($method)*,
            Self::Bing(inner) => inner.$($method)*,
            Self::DeepL(inner) => inner.$($method)*,
            Self::Kagi(inner) => inner.$($method)*,
            Self::LibreTranslate(inner) => inner.$($method)*,
            Self::Lingva(inner) => inner.$($method)*,
            Self::Yandex(inner) => inner.$($method)*,
        }
    };
}

pub enum AnyProvider {
    Google(GoogleProvider),
    Strata(StrataProvider),
    Bing(BingProvider),
    DeepL(DeepLProvider),
    Kagi(KagiProvider),
    LibreTranslate(LibreTranslateProvider),
    Lingva(LingvaProvider),
    Yandex(YandexProvider),
}

impl AnyProvider {
    pub fn name(&self) -> &'static str {
        delegate!(self, name())
    }

    pub fn prettyname(&self) -> &'static str {
        delegate!(self, prettyname())
    }

    pub fn capabilities(&self) -> Capabilities {
        delegate!(self, capabilities())
    }

    pub fn features(&self) -> Features {
        delegate!(self, features())
    }

    pub fn src_languages(&self) -> &[String] {
        delegate!(self, src_languages())
    }

    pub fn dest_languages(&self) -> &[String] {
        delegate!(self, dest_languages())
    }

    pub fn settings(&self) -> &ProviderSettings {
        delegate!(self, settings())
    }

    pub fn defaults(&self) -> &ProviderDefaults {
        self.settings().defaults()
    }

    pub fn langs(&self) -> &LangRegistry {
        delegate!(self, langs())
    }

    pub fn chars_limit(&self) -> i64 {
        delegate!(self, chars_limit())
    }

    pub fn history(&self) -> &[Translation] {
        delegate!(self, history())
    }

    pub fn history_mut(&mut self) -> &mut Vec<Translation> {
        delegate!(self, history_mut())
    }

    pub fn lang_aliases(&self) -> HashMap<String, String> {
        delegate!(self, lang_aliases())
    }

    pub fn lang_comp(&self) -> LangComparison {
        delegate!(self, lang_comp())
    }

    pub fn tts_languages(&self) -> Vec<String> {
        self.langs().tts_languages.clone()
    }

    // --- feature helpers -------------------------------------------------

    pub fn supports_instances(&self) -> bool {
        self.features().contains(Features::INSTANCES)
    }
    pub fn supports_api_key(&self) -> bool {
        self.features().contains(Features::API_KEY) || self.features().contains(Features::API_KEY_REQUIRED)
    }
    pub fn api_key_required(&self) -> bool {
        self.features().contains(Features::API_KEY_REQUIRED)
    }
    pub fn supports_api_usage(&self) -> bool {
        self.features().contains(Features::API_KEY_USAGE)
    }
    pub fn supports_model(&self) -> bool {
        self.features().contains(Features::MODEL)
    }
    pub fn supports_thinking(&self) -> bool {
        self.features().contains(Features::THINKING)
    }
    pub fn supports_detection(&self) -> bool {
        self.features().contains(Features::DETECTION)
    }
    pub fn supports_mistakes(&self) -> bool {
        self.features().contains(Features::MISTAKES)
    }
    pub fn supports_pronunciation(&self) -> bool {
        self.features().contains(Features::PRONUNCIATION)
    }
    pub fn supports_suggestions(&self) -> bool {
        self.features().contains(Features::SUGGESTIONS)
    }

    pub fn cmp_langs(&self, a: &str, b: &str) -> bool {
        delegate!(self, cmp_langs(a, b))
    }

    pub fn normalize_lang_code(&self, code: &str) -> String {
        delegate!(self, normalize_lang_code(code))
    }

    pub fn reset_instance_url(&self) {
        self.set_instance_url("")
    }
    pub fn reset_api_key(&self) {
        self.set_api_key("")
    }
    pub fn reset_model(&self) {
        self.set_model("")
    }
    pub fn reset_src_langs(&self) {
        self.set_recent_src_langs(&[])
    }
    pub fn reset_dest_langs(&self) {
        self.set_recent_dest_langs(&[])
    }

    // --- settings-backed properties --------------------------------------

    pub fn instance_url(&self) -> String {
        self.settings().instance_url()
    }
    pub fn set_instance_url(&self, url: &str) {
        self.settings().set_instance_url(url)
    }
    pub fn api_key(&self) -> String {
        self.settings().api_key()
    }
    pub fn set_api_key(&self, key: &str) {
        self.settings().set_api_key(key)
    }
    pub fn model(&self) -> String {
        self.settings().model()
    }
    pub fn set_model(&self, model: &str) {
        self.settings().set_model(model)
    }
    pub fn thinking(&self) -> bool {
        self.settings().thinking()
    }
    pub fn set_thinking(&self, enabled: bool) {
        self.settings().set_thinking(enabled)
    }
    pub fn recent_src_langs(&self) -> Vec<String> {
        self.settings().src_langs()
    }
    pub fn set_recent_src_langs(&self, langs: &[String]) {
        self.settings().set_src_langs(langs)
    }
    pub fn recent_dest_langs(&self) -> Vec<String> {
        self.settings().dest_langs()
    }
    pub fn set_recent_dest_langs(&self, langs: &[String]) {
        self.settings().set_dest_langs(langs)
    }
    pub fn get_lang_name(&self, code: &str) -> String {
        delegate!(self, get_lang_name_default(code))
    }

    // --- async provider API ----------------------------------------------

    pub async fn init_trans(&mut self) -> ProviderResult<()> {
        delegate!(self, init_trans().await)
    }

    pub async fn init_tts(&mut self) -> ProviderResult<()> {
        delegate!(self, init_tts().await)
    }

    pub async fn translate(&mut self, request: TranslationRequest) -> ProviderResult<Translation> {
        delegate!(self, translate(request).await)
    }

    pub async fn speech(&mut self, text: &str, language: &str) -> ProviderResult<PathBuf> {
        delegate!(self, speech(text, language).await)
    }

    pub async fn suggest(&mut self, text: &str, src: &str, dest: &str, suggestion: &str) -> ProviderResult<bool> {
        delegate!(self, suggest(text, src, dest, suggestion).await)
    }

    pub async fn api_char_usage(&mut self) -> ProviderResult<(i64, i64)> {
        delegate!(self, api_char_usage().await)
    }

    pub async fn validate_instance(&mut self, url: &str) -> ProviderResult<bool> {
        delegate!(self, validate_instance(url).await)
    }

    pub async fn validate_api_key(&mut self, key: &str) -> ProviderResult<bool> {
        delegate!(self, validate_api_key(key).await)
    }

    pub async fn validate_model(&mut self, model: &str) -> ProviderResult<bool> {
        delegate!(self, validate_model(model).await)
    }

    pub fn dest_langs_for(&self, code: &str) -> Vec<String> {
        delegate!(self, dest_langs_for(code))
    }
}

impl GoogleProvider {
    /// Exposed for the enum delegate; mirrors `self.tts_languages`.
    pub fn tts_languages(&self) -> Vec<String> {
        self.langs.tts_languages.clone()
    }

    /// Exposed for the enum delegate; mirrors `BaseProvider.get_lang_name`.
    pub fn get_lang_name(&self, code: &str) -> String {
        self.langs.get_lang_name(code)
    }
}
