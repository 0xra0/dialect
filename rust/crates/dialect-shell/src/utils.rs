// Copyright 2024 Mufeed Ali
// Copyright 2024 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/utils.py` and the small pure helpers embedded in
//! `dialect/window.py`. Keeping them free of GTK types makes the behaviour
//! easy to check against the Python implementation.

use std::collections::HashSet;

/// `find_item_match`: first item of `list1` that also occurs in `list2`.
pub fn find_item_match(list1: &[String], list2: &[String]) -> Option<String> {
    let set_to_check: HashSet<&str> = list2.iter().map(String::as_str).collect();
    list1
        .iter()
        .find(|item| set_to_check.contains(item.as_str()))
        .cloned()
}

/// `first_exclude`: first item that is not `exclude`.
pub fn first_exclude(list: &[String], exclude: &str) -> Option<String> {
    list.iter().find(|item| item.as_str() != exclude).cloned()
}

/// Python's list.pop() semantics with the guards used by `_on_src_lang_changed`
/// and `_on_dest_lang_changed`: remove an existing entry (case-insensitive
/// fallback), truncate a full recent-languages list, then insert at the front.
pub fn remember_lang(recent: &mut Vec<String>, code: &str, limit: usize) {
    if let Some(index) = recent.iter().position(|item| item == code) {
        recent.remove(index);
    } else if let Some(index) = recent
        .iter()
        .position(|item| item.eq_ignore_ascii_case(code))
    {
        recent.remove(index);
    } else if recent.len() == limit {
        recent.pop();
    }
    recent.insert(0, code.to_string());
}

/// Strip an HTTP(S) prefix from an instance URL, as the provider preferences
/// page does for every provider except Strata.
pub fn normalize_instance_url(value: &str) -> String {
    let value = value.trim();
    let mut rest = value;
    for prefix in ["http://", "https://"] {
        if let Some(stripped) = rest.strip_prefix(prefix) {
            rest = stripped;
            break;
        }
    }
    if let Some(stripped) = rest.strip_prefix("www.") {
        rest = stripped;
    }
    rest.trim().trim_matches('/').to_string()
}

/// Strata keeps an explicit scheme, only stripping surrounding whitespace and
/// slashes (`new_value.strip().strip("/")` in Python).
pub fn normalize_strata_url(value: &str) -> String {
    value.trim().trim_matches('/').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn finds_first_shared_item() {
        assert_eq!(
            find_item_match(&strings(&["fr", "de", "es"]), &strings(&["es", "de"])),
            Some("de".into())
        );
        assert_eq!(find_item_match(&strings(&["fr"]), &strings(&["de"])), None);
    }

    #[test]
    fn excludes_item() {
        assert_eq!(
            first_exclude(&strings(&["en", "fr", "en"]), "en"),
            Some("fr".into())
        );
        assert_eq!(first_exclude(&strings(&["en"]), "en"), None);
    }

    #[test]
    fn recent_languages_follow_python_order() {
        let mut recent = strings(&["en", "fr", "es", "de"]);
        remember_lang(&mut recent, "FR", 4);
        assert_eq!(recent, strings(&["FR", "en", "es", "de"]));
        remember_lang(&mut recent, "it", 4);
        assert_eq!(recent, strings(&["it", "FR", "en", "es"]));
    }

    #[test]
    fn instance_url_normalization_matches_python() {
        assert_eq!(normalize_instance_url(" https://www.example.com/ "), "example.com");
        assert_eq!(normalize_instance_url("HTTP://Example.COM/path/"), "HTTP://Example.COM/path");
        assert_eq!(normalize_strata_url(" http://localhost:8080/v1/ "), "http://localhost:8080/v1");
    }
}
