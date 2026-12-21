// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in test against a running Strata server. Configure the provider through
//! GSettings/keyfile (or the running desktop session) before running:
//! `cargo test -p dialect-shell --test real_strata -- --ignored`.

use dialect_documents::load_document;
use dialect_providers::modules::strata::StrataProvider;
use dialect_providers::{AnyProvider, Provider};
use dialect_shell::document_flow::translate_document_text;

fn has_cyrillic(text: &str) -> bool {
    text.chars().any(|c| ('\u{0400}'..='\u{04FF}').contains(&c))
}

#[test]
#[ignore = "requires a running Strata server and configured provider settings"]
fn real_strata_translates_json_document() {
    glib::MainContext::new().block_on(async {
        let mut provider = StrataProvider::new();
        provider.init_trans().await.expect("Strata init_trans");
        let mut provider = AnyProvider::Strata(provider);

        let dir = std::env::temp_dir().join(format!("dialect-real-strata-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("input.json");
        std::fs::write(&source, r#"{"title":"Hello","note":"Good morning"}"#).unwrap();

        let mut document = load_document(&source).unwrap();
        for index in 0..document.segments.len() {
            let text = document.segments[index].text.clone();
            let translated = translate_document_text(&mut provider, &text, "en", "uk", 5000)
                .await
                .expect("Strata document segment translation");
            assert!(!translated.is_empty(), "empty translation for {text:?}");
            document.apply(index, &translated);
        }

        let output = dir.join("output.json");
        document.save(&output).unwrap();
        let saved = std::fs::read_to_string(&output).unwrap();
        let value: serde_json::Value = serde_json::from_str(&saved).unwrap();
        let title = value["title"].as_str().unwrap();
        let note = value["note"].as_str().unwrap();
        assert!(has_cyrillic(title), "title was not translated: {title:?}");
        assert!(has_cyrillic(note), "note was not translated: {note:?}");
        let _ = std::fs::remove_dir_all(&dir);
    });
}

#[test]
#[ignore = "requires a running Strata server and configured provider settings"]
fn real_strata_translates_uk_to_en() {
    glib::MainContext::new().block_on(async {
        let mut provider = StrataProvider::new();
        provider.init_trans().await.expect("Strata init_trans");
        assert!(provider.validate_instance("127.0.0.1:8087").await.unwrap());
        assert!(provider.validate_model("qwen4-35b-a3b").await.unwrap());
        assert!(!provider.validate_model(" ").await.unwrap());
        let translation = provider
            .translate(dialect_providers::TranslationRequest::new(
                "Привіт, як справи?",
                "uk",
                "en",
            ))
            .await
            .expect("Strata uk->en translation");
        assert!(
            translation.text.chars().any(|c| c.is_ascii_alphabetic()),
            "translation should contain Latin text: {:?}",
            translation.text
        );
        println!("uk->en translation: {}", translation.text);
    });
}
