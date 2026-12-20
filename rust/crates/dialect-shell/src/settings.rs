// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// Copyright 2023 Libretto
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/settings.py`, with the provider registry helpers from
//! `dialect/providers/__init__.py` used by `active_translator` / `active_tts`.

use std::cell::RefCell;
use std::rc::Rc;

use gio::prelude::*;

use crate::defines::APP_ID;
use dialect_providers::modules;

/// Make the schema compiled by `build.rs` visible to GLib. Python gets this
/// from the installed data dir; a Rust build runs straight from the checkout.
pub fn ensure_schema_env() {
    // Development builds use the schema compiled by build.rs. Installed
    // binaries fall back to the system schema directory from XDG_DATA_DIRS.
    let compiled_schema_dir = std::path::Path::new(env!("DIALECT_SCHEMA_DIR"));
    if std::env::var_os("GSETTINGS_SCHEMA_DIR").is_none() && compiled_schema_dir.exists() {
        std::env::set_var("GSETTINGS_SCHEMA_DIR", env!("DIALECT_SCHEMA_DIR"));
    }
}

type ProviderChangedCallback = Box<dyn Fn(&str, &str)>;

/// GSettings-backed application settings.
///
/// The Python version subclasses `Gio.Settings` and emits a detailed
/// `provider-changed` signal. A plain wrapper keeps the same observable
/// behaviour: settings are shared through `Rc`, and listeners registered with
/// [`Settings::connect_provider_changed`] receive `(kind, name)`.
pub struct Settings {
    settings: gio::Settings,
    translators: gio::Settings,
    tts: gio::Settings,
    provider_changed: RefCell<Vec<ProviderChangedCallback>>,
}

thread_local! {
    static INSTANCE: RefCell<Option<Rc<Settings>>> = const { RefCell::new(None) };
}

impl Settings {
    /// Equivalent of `Settings.new()`.
    pub fn new() -> Rc<Self> {
        ensure_schema_env();
        let settings = gio::Settings::new(APP_ID);
        let translators = settings.child("translators");
        let tts = settings.child("tts");
        Rc::new(Self {
            settings,
            translators,
            tts,
            provider_changed: RefCell::new(Vec::new()),
        })
    }

    /// Equivalent of `Settings.get()`, the process-wide singleton.
    pub fn get() -> Rc<Self> {
        INSTANCE.with(|cell| {
            let mut slot = cell.borrow_mut();
            slot.get_or_insert_with(Self::new).clone()
        })
    }

    /// Raw main schema, for `bind` calls that mirror Python's
    /// `Settings.get().bind(...)`.
    pub fn gio(&self) -> &gio::Settings {
        &self.settings
    }

    /// Raw `translators` child schema.
    pub fn translators(&self) -> &gio::Settings {
        &self.translators
    }

    /// Raw `tts` child schema.
    pub fn tts(&self) -> &gio::Settings {
        &self.tts
    }

    /// Connect to the detailed `provider-changed` signal.
    pub fn connect_provider_changed<F: Fn(&str, &str) + 'static>(&self, callback: F) {
        self.provider_changed.borrow_mut().push(Box::new(callback));
    }

    fn emit_provider_changed(&self, kind: &str, name: &str) {
        let callbacks = self.provider_changed.borrow();
        for callback in callbacks.iter() {
            callback(kind, name);
        }
    }

    // --- translators ------------------------------------------------------

    pub fn translators_list(&self) -> Vec<String> {
        self.translators.strv("list").into_iter().map(|v| v.to_string()).collect()
    }

    pub fn set_translators_list(&self, translators: &[String]) {
        let _ = self.translators.set_strv("list", translators);
    }

    pub fn active_translator(&self) -> String {
        let value = self.translators.string("active").to_string();
        if modules::check_translator_availability(&value) {
            return value;
        }
        self.set_active_translator(modules::get_fallback_translator_name());
        modules::get_fallback_translator_name().to_string()
    }

    pub fn set_active_translator(&self, translator: &str) {
        let _ = self.translators.set_string("active", translator);
        self.emit_provider_changed("translator", translator);
    }

    // --- window -----------------------------------------------------------

    pub fn window_size(&self) -> (i32, i32) {
        let value: Vec<i32> = self.settings.value("window-size").get().unwrap_or_default();
        match value.as_slice() {
            [width, height] => (*width, *height),
            _ => (0, 0),
        }
    }

    pub fn set_window_size(&self, width: i32, height: i32) {
        let _ = self.settings.set_value("window-size", &glib::Variant::from(vec![width, height]));
    }

    // --- translation shortcuts -------------------------------------------

    /// `"<Primary>Return"` or `"Return"`.
    pub fn translate_accel(&self) -> &'static str {
        match self.translate_accel_value() {
            0 => "<Primary>Return",
            1 => "Return",
            _ => "<Primary>Return",
        }
    }

    pub fn translate_accel_value(&self) -> i32 {
        self.settings.int("translate-accel")
    }

    // --- fonts ------------------------------------------------------------

    pub fn custom_default_font_size(&self) -> bool {
        self.settings.boolean("custom-default-font-size")
    }

    pub fn set_custom_default_font_size(&self, enabled: bool) {
        let _ = self.settings.set_boolean("custom-default-font-size", enabled);
    }

    pub fn default_font_size(&self) -> i32 {
        self.settings.int("default-font-size")
    }

    pub fn set_default_font_size(&self, size: i32) {
        let _ = self.settings.set_int("default-font-size", size);
    }

    /// Parse the trailing number of `Gtk.Settings:gtk-font-name`, falling
    /// back to 11 like the Python implementation.
    pub fn system_font_size(&self) -> i32 {
        let name = gtk4::Settings::default()
            .map(|settings| settings.property::<String>("gtk-font-name"));
        name.and_then(|name| {
            name.split_whitespace().next_back().and_then(|token| {
                let parsed: Result<i32, _> = token.parse();
                parsed.ok()
            })
        })
        .unwrap_or(11)
    }

    // --- TTS --------------------------------------------------------------

    pub fn active_tts(&self) -> String {
        let mut value = self.tts.string("active").to_string();
        if !value.is_empty() && !modules::tts().contains_key(value.as_str()) {
            value.clear();
            self.set_active_tts("");
        }
        value
    }

    pub fn set_active_tts(&self, tts: &str) {
        let _ = self.tts.set_string("active", tts);
        self.emit_provider_changed("tts", tts);
    }

    // --- other preferences ------------------------------------------------

    pub fn color_scheme(&self) -> String {
        self.settings.string("color-scheme").to_string()
    }

    pub fn set_color_scheme(&self, scheme: &str) {
        let _ = self.settings.set_string("color-scheme", scheme);
    }

    pub fn live_translation(&self) -> bool {
        self.settings.boolean("live-translation")
    }

    pub fn set_live_translation(&self, state: bool) {
        let _ = self.settings.set_boolean("live-translation", state);
    }

    pub fn sp_translation(&self) -> bool {
        self.settings.boolean("sp-translation")
    }

    pub fn set_sp_translation(&self, state: bool) {
        let _ = self.settings.set_boolean("sp-translation", state);
    }

    pub fn show_pronunciation(&self) -> bool {
        self.settings.boolean("show-pronunciation")
    }

    pub fn show_pronunciation_variant(&self) -> glib::Variant {
        self.settings.value("show-pronunciation")
    }

    pub fn set_show_pronunciation(&self, state: bool) {
        let _ = self.settings.set_boolean("show-pronunciation", state);
    }

    pub fn src_auto(&self) -> bool {
        self.settings.boolean("src-auto")
    }

    pub fn set_src_auto(&self, state: bool) {
        let _ = self.settings.set_boolean("src-auto", state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_schema_reads_defaults() {
        let settings = Settings::new();
        assert!(modules::check_translator_availability(&settings.active_translator()));
        assert_eq!(settings.translate_accel(), "<Primary>Return");
        assert!(matches!(settings.translate_accel_value(), 0 | 1 | 2));
        assert!(settings.window_size().0 >= 0);
        assert_eq!(settings.color_scheme(), "auto");
    }

    #[test]
    fn provider_changed_signal_carries_kind_and_name() {
        let settings = Settings::new();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let sink = seen.clone();
        settings.connect_provider_changed(move |kind, name| {
            sink.borrow_mut().push((kind.to_string(), name.to_string()));
        });
        let old = settings.active_tts();
        settings.set_active_tts(&old);
        assert!(!seen.borrow().is_empty());
        assert_eq!(seen.borrow().last().unwrap(), &("tts".to_string(), old));
    }
}
