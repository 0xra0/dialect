// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/`.

pub mod any;
pub mod base;
pub mod languages;
pub mod modules;
pub mod settings;

pub use any::AnyProvider;
pub use base::{
    Capabilities, Features, LangComparison, LangModel, LangRegistry, Provider, ProviderDefaults,
    ProviderResult, Translation, TranslationMistake, TranslationPronunciation, TranslationRequest,
};
pub use dialect_session::{ProviderError, RequestError};
pub use settings::ProviderSettings;
