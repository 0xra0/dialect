// SPDX-License-Identifier: GPL-3.0-or-later
//! The registry must expose every provider under its declared name.

use dialect_providers::modules::{modules, translators, tts};

#[test]
fn registry_matches_declared_names() {
    let all = modules();
    assert_eq!(
        all.keys().copied().collect::<Vec<_>>(),
        vec!["bing", "deepl", "google", "kagi", "libretranslate", "lingva", "strata", "yandex"]
    );
    for (key, factory) in &all {
        let provider = factory();
        assert_eq!(provider.name(), *key, "provider {key} reports a different name");
        assert!(!provider.prettyname().is_empty(), "provider {key} has no pretty name");
    }
}

#[test]
fn capability_registries_are_partitions_of_modules() {
    let all: Vec<_> = modules().keys().copied().collect();
    let trans: Vec<_> = translators().keys().copied().collect();
    let speech: Vec<_> = tts().keys().copied().collect();

    for name in trans.iter().chain(speech.iter()) {
        assert!(all.contains(name), "{name} missing from modules()");
    }
    assert!(trans.contains(&"google") && trans.contains(&"strata") && trans.contains(&"deepl"));
    assert_eq!(speech, vec!["google", "lingva"]);
}
