// SPDX-License-Identifier: GPL-3.0-or-later
//! The registry exposes only the local OpenAI-compatible provider.

use dialect_providers::modules::{modules, translators, tts};

#[test]
fn registry_matches_declared_names() {
    let all = modules();
    assert_eq!(all.keys().copied().collect::<Vec<_>>(), vec!["strata"]);
    for (key, factory) in &all {
        let provider = factory();
        assert_eq!(provider.name(), *key, "provider {key} reports a different name");
        assert!(!provider.prettyname().is_empty(), "provider {key} has no pretty name");
    }
}

#[test]
fn capability_registries_are_partitions_of_modules() {
    let trans: Vec<_> = translators().keys().copied().collect();
    let speech: Vec<_> = tts().keys().copied().collect();
    assert_eq!(trans, vec!["strata"]);
    assert!(speech.is_empty(), "no TTS provider should be registered");
}
