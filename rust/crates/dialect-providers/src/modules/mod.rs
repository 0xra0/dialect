// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Provider modules, the Rust equivalent of `dialect/providers/modules/`.
//!
//! Python discovers modules with `pkgutil.iter_modules`; Rust has no runtime
//! reflection, so the registry below is the explicit list. This is the one
//! place a new provider must be added.

pub mod bing;
pub mod deepl;
pub mod google;
pub mod google_data;
pub mod kagi;
pub mod libretrans;
pub mod lingva;
pub mod strata;
pub mod tokenize;
pub mod yandex;

use std::collections::BTreeMap;

use crate::any::AnyProvider;
use crate::base::Capabilities;

/// Constructor for a provider, registered by module name.
pub type Factory = fn() -> AnyProvider;

/// `MODULES` from `dialect/providers/__init__.py`, keyed by provider name.
pub fn modules() -> BTreeMap<&'static str, Factory> {
    let mut out: BTreeMap<&'static str, Factory> = BTreeMap::new();
    out.insert("google", || AnyProvider::Google(google::GoogleProvider::new()));
    out.insert("strata", || AnyProvider::Strata(strata::StrataProvider::new()));
    out.insert("bing", || AnyProvider::Bing(bing::BingProvider::new()));
    out.insert("deepl", || AnyProvider::DeepL(deepl::DeepLProvider::new()));
    out.insert("kagi", || AnyProvider::Kagi(kagi::KagiProvider::new()));
    out.insert("libretranslate", || AnyProvider::LibreTranslate(libretrans::LibreTranslateProvider::new()));
    out.insert("lingva", || AnyProvider::Lingva(lingva::LingvaProvider::new()));
    out.insert("yandex", || AnyProvider::Yandex(yandex::YandexProvider::new()));
    out
}

/// `TRANSLATORS`: provider name → factory, ordered by name for stable UI.
pub fn translators() -> BTreeMap<&'static str, Factory> {
    modules()
        .into_iter()
        .filter(|(name, factory)| has_capability(factory, Capabilities::TRANSLATION, name))
        .collect()
}

/// `TTS`: providers with text-to-speech.
pub fn tts() -> BTreeMap<&'static str, Factory> {
    modules()
        .into_iter()
        .filter(|(name, factory)| has_capability(factory, Capabilities::TTS, name))
        .collect()
}

/// Constructing a provider is cheap (no network), so capability filtering
/// builds one and inspects it.
fn has_capability(factory: &Factory, capability: Capabilities, name: &str) -> bool {
    let provider = factory();
    if provider.name() != name {
        log::warn!("provider module {name} reports name {}", provider.name());
    }
    provider.capabilities().contains(capability)
}

/// `check_translator_availability`.
pub fn check_translator_availability(name: &str) -> bool {
    translators().contains_key(name)
}

/// `get_fallback_translator_name`.
pub fn get_fallback_translator_name() -> &'static str {
    translators().keys().next().copied().unwrap_or("")
}
