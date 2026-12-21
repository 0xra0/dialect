// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Provider modules. This fork keeps only the local OpenAI-compatible
//! provider (`strata`); the concrete provider supports any OpenAI-style
//! server configured with an instance URL, optional API key and model.

pub mod strata;

use std::collections::BTreeMap;

use crate::any::AnyProvider;
use crate::base::Capabilities;

/// Constructor for a provider, registered by module name.
pub type Factory = fn() -> AnyProvider;

/// `MODULES`: the local OpenAI-compatible provider only.
pub fn modules() -> BTreeMap<&'static str, Factory> {
    let mut out: BTreeMap<&'static str, Factory> = BTreeMap::new();
    out.insert("strata", || AnyProvider::Strata(strata::StrataProvider::new()));
    out
}

/// `TRANSLATORS`: provider name → factory, ordered by name for stable UI.
pub fn translators() -> BTreeMap<&'static str, Factory> {
    modules()
        .into_iter()
        .filter(|(name, factory)| has_capability(factory, Capabilities::TRANSLATION, name))
        .collect()
}

/// `TTS`: no local TTS provider is shipped in this fork.
pub fn tts() -> BTreeMap<&'static str, Factory> {
    modules()
        .into_iter()
        .filter(|(name, factory)| has_capability(factory, Capabilities::TTS, name))
        .collect()
}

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
