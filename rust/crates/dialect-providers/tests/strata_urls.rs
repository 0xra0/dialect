// SPDX-License-Identifier: GPL-3.0-or-later
//! Differential check of `StrataProvider::url_for` against the Python original.

use dialect_providers::modules::strata::StrataProvider;

#[test]
fn url_for_matches_python() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/strata_urls.json");
    let raw = std::fs::read_to_string(path).expect("fixture present");
    let cases: std::collections::BTreeMap<String, Vec<String>> =
        serde_json::from_str(&raw).expect("fixture json");
    assert!(!cases.is_empty());

    for (host, expected) in cases {
        let models = StrataProvider::url_for(&host, "/models");
        let chat = StrataProvider::url_for(&host, "/chat/completions");
        assert_eq!(models, expected[0], "models URL for host {host:?}");
        assert_eq!(chat, expected[1], "chat URL for host {host:?}");
    }
}
