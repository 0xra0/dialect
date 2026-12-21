// Copyright 2024 Mufeed Ali
// Copyright 2024 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/providers/settings.py`.
//!
//! Per-provider settings live in GSettings under
//! `/app/drey/Dialect/translators/<name>/`, while the API key is stored in
//! libsecret under the app's schema. The Python version lazily migrates any
//! key that is still in GSettings into the keyring; that migration is kept
//! here so an existing install behaves identically after the port.

use std::cell::RefCell;
use std::collections::HashMap;

use gio::prelude::*;
use libsecret as secret;
use secret::COLLECTION_DEFAULT;

use crate::base::{APP_ID, ProviderDefaults};

fn secrets_schema() -> secret::Schema {
    secret::Schema::new(
        APP_ID,
        secret::SchemaFlags::NONE,
        HashMap::from([("provider", secret::SchemaAttributeType::String)]),
    )
}

/// `ProviderSettings` from the Python app.
pub struct ProviderSettings {
    pub name: String,
    settings: std::sync::OnceLock<gio::Settings>,
    defaults: ProviderDefaults,
    api_key: RefCell<Option<String>>,
}

impl ProviderSettings {
    /// Equivalent of `ProviderSettings(name, defaults)`.
    pub fn new(name: &str, defaults: ProviderDefaults) -> Self {
        Self {
            name: name.to_string(),
            settings: std::sync::OnceLock::new(),
            defaults,
            api_key: RefCell::new(None),
        }
    }

    fn settings(&self) -> &gio::Settings {
        self.settings.get_or_init(|| {
            gio::Settings::with_path(
                &format!("{APP_ID}.translator"),
                &format!("/app/drey/Dialect/translators/{}/", self.name),
            )
        })
    }

    pub fn gio(&self) -> &gio::Settings {
        self.settings()
    }

    /// Provider defaults, used by the preferences page to compare against
    /// saved values (Python's `provider.defaults[...]`).
    pub fn defaults(&self) -> &ProviderDefaults {
        &self.defaults
    }

    fn secret_attrs(&self) -> HashMap<&str, &str> {
        HashMap::from([("provider", self.name.as_str())])
    }

    /// `instance_url` property: empty value falls back to the provider default.
    pub fn instance_url(&self) -> String {
        let value = self.settings().string("instance-url").to_string();
        if value.is_empty() {
            self.defaults.instance_url.clone()
        } else {
            value
        }
    }

    pub fn set_instance_url(&self, url: &str) {
        let _ = self.settings().set_string("instance-url", url);
    }

    /// `api_key` property, including the GSettings → keyring migration.
    pub fn api_key(&self) -> String {
        if let Some(cached) = self.api_key.borrow().as_ref() {
            return cached.clone();
        }

        // Old installs may still have the key in GSettings; migrate it once.
        let legacy = self.settings().string("api-key").to_string();
        if !legacy.is_empty() {
            self.set_api_key(&legacy);
            let _ = self.settings().set_string("api-key", "");
            return legacy;
        }

        let attrs = self.secret_attrs();
        let schema = secrets_schema();
        match secret::password_lookup_sync(Some(&schema), attrs, gio::Cancellable::NONE) {
            Ok(Some(password)) => {
                let password = password.to_string();
                *self.api_key.borrow_mut() = Some(password.clone());
                password
            }
            Ok(None) => self.defaults.api_key.clone(),
            Err(err) => {
                log::warn!("{err}");
                self.defaults.api_key.clone()
            }
        }
    }

    pub fn set_api_key(&self, api_key: &str) {
        let attrs = self.secret_attrs();
        let schema = secrets_schema();
        let result = if api_key.is_empty() {
            *self.api_key.borrow_mut() = None;
            secret::password_clear_sync(Some(&schema), attrs, gio::Cancellable::NONE).map(|_| ())
        } else {
            secret::password_store_sync(
                Some(&schema),
                attrs,
                Some(COLLECTION_DEFAULT),
                &format!("Dialect provider API KEY for {}", self.name),
                api_key,
                gio::Cancellable::NONE,
            )
            .map(|_| *self.api_key.borrow_mut() = Some(api_key.to_string()))
        };

        if let Err(err) = result {
            log::warn!("{err}");
        }
        // The Python code fakes a `changed::api-key` emission so the UI
        // reloads; that is done by the caller in Rust since providers hold a
        // plain settings object.
        self.settings().emit_by_name_with_details::<()>(
            "changed",
            glib::Quark::from_str("api-key"),
            &[&"api-key"],
        );
    }

    pub fn model(&self) -> String {
        let value = self.settings().string("model").to_string();
        if value.is_empty() {
            self.defaults.model.clone()
        } else {
            value
        }
    }

    pub fn set_model(&self, model: &str) {
        let _ = self.settings().set_string("model", model);
    }

    pub fn thinking(&self) -> bool {
        self.settings().boolean("thinking")
    }

    pub fn set_thinking(&self, enabled: bool) {
        let _ = self.settings().set_boolean("thinking", enabled);
    }

    pub fn src_langs(&self) -> Vec<String> {
        let langs: Vec<String> = self.settings().strv("src-langs").iter().map(|s| s.to_string()).collect();
        if langs.is_empty() {
            self.defaults.src_langs.clone()
        } else {
            langs
        }
    }

    pub fn set_src_langs(&self, langs: &[String]) {
        let _ = self.settings().set_strv("src-langs", langs);
    }

    /// Last explicitly selected source language (may be `"auto"`).
    pub fn selected_src_lang(&self) -> String {
        self.settings().string("src-lang").to_string()
    }

    pub fn set_selected_src_lang(&self, lang: &str) {
        let _ = self.settings().set_string("src-lang", lang);
    }

    /// Last explicitly selected destination language.
    pub fn selected_dest_lang(&self) -> String {
        self.settings().string("dest-lang").to_string()
    }

    pub fn set_selected_dest_lang(&self, lang: &str) {
        let _ = self.settings().set_string("dest-lang", lang);
    }

    pub fn dest_langs(&self) -> Vec<String> {
        let langs: Vec<String> = self.settings().strv("dest-langs").iter().map(|s| s.to_string()).collect();
        if langs.is_empty() {
            self.defaults.dest_langs.clone()
        } else {
            langs
        }
    }

    pub fn set_dest_langs(&self, langs: &[String]) {
        let _ = self.settings().set_strv("dest-langs", langs);
    }
}
