// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of the GObject list models in `dialect/languages.py` and
//! `dialect/providers/__init__.py`. `gio::ListStore` provides the same
//! `Gio.ListModel` interface Python implements by hand, so the Rust side only
//! needs the item types and the small amount of bookkeeping around them.

use std::cell::RefCell;

use gio::prelude::*;
use glib::subclass::prelude::*;

use dialect_providers::modules::{self, Factory};

/// `LangObject`.
mod lang_object {
    use super::*;

    #[derive(Default, glib::Properties)]
    #[properties(wrapper_type = super::LangObject)]
    pub struct LangObject {
        #[property(get, set)]
        code: RefCell<String>,
        #[property(get, set)]
        name: RefCell<String>,
        #[property(get, set)]
        selected: RefCell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LangObject {
        const NAME: &'static str = "LangObject";
        type Type = super::LangObject;
    }

    #[glib::derived_properties]
    impl ObjectImpl for LangObject {}
}

glib::wrapper! {
    pub struct LangObject(ObjectSubclass<lang_object::LangObject>);
}

impl LangObject {
    pub fn new(code: &str, name: &str, selected: bool) -> Self {
        glib::Object::builder()
            .property("code", code)
            .property("name", name)
            .property("selected", selected)
            .build()
    }

}

/// `LanguagesListModel`: a list of [`LangObject`]s built from language codes.
#[derive(Clone)]
pub struct LanguageList {
    store: gio::ListStore,
}

impl LanguageList {
    pub fn new() -> Self {
        Self {
            store: gio::ListStore::new::<LangObject>(),
        }
    }

    pub fn model(&self) -> &gio::ListStore {
        &self.store
    }

    pub fn store(&self) -> &gio::ListStore {
        &self.store
    }

    /// Python `set_langs(langs, auto)`: optionally prepend the `auto` row and
    /// fall back to the raw code when no translated name is available.
    pub fn set_langs<F>(&self, langs: &[String], auto: bool, names_func: &F)
    where
        F: Fn(&str) -> String,
    {
        self.store.remove_all();
        if auto {
            self.store.append(&LangObject::new("auto", &gettext("Auto"), false));
        }
        for code in langs {
            let name = names_func(code);
            let name = if name.is_empty() { code.clone() } else { name };
            self.store.append(&LangObject::new(code, &name, false));
        }
    }

    pub fn set_selected(&self, code: &str) {
        for item in self.store.iter::<LangObject>().flatten() {
            item.set_selected(item.code() == code);
        }
    }

    pub fn len(&self) -> u32 {
        self.store.n_items()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for LanguageList {
    fn default() -> Self {
        Self::new()
    }
}

/// `gettext` with the Python launcher's `dialect` → `dialect-cldr-langs`
/// fallback chain.
pub fn gettext(msgid: &str) -> String {
    let ui = glib::dgettext(Some("dialect"), msgid).to_string();
    if ui != msgid {
        return ui;
    }
    let fallback = glib::dgettext(Some("dialect-cldr-langs"), msgid).to_string();
    if fallback != msgid {
        fallback
    } else {
        ui
    }
}

/// `pgettext` variant used by `dialect/languages.py::get_lang_name` and the
/// shortcuts window contexts.
pub fn pgettext(context: &str, msgid: &str) -> String {
    let ui = glib::dpgettext2(Some("dialect"), context, msgid).to_string();
    if ui != msgid {
        return ui;
    }
    let fallback = glib::dpgettext2(Some("dialect-cldr-langs"), context, msgid).to_string();
    if fallback != msgid {
        fallback
    } else {
        ui
    }
}

/// `ProviderObject`. A `None` factory is the `Disabled` entry inserted by
/// `ProvidersListModel(..., show_disabled=True)`.
mod provider_object {
    use super::*;

    #[derive(Default, glib::Properties)]
    #[properties(wrapper_type = super::ProviderObject)]
    pub struct ProviderObject {
        #[property(get, set)]
        name: RefCell<String>,
        #[property(get, set)]
        prettyname: RefCell<String>,
        pub factory: RefCell<Option<Factory>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ProviderObject {
        const NAME: &'static str = "ProviderObject";
        type Type = super::ProviderObject;
    }

    #[glib::derived_properties]
    impl ObjectImpl for ProviderObject {}
}

glib::wrapper! {
    pub struct ProviderObject(ObjectSubclass<provider_object::ProviderObject>);
}

impl ProviderObject {
    pub fn new(name: &str, prettyname: &str, factory: Option<Factory>) -> Self {
        let object: Self = glib::Object::builder()
            .property("name", name)
            .property("prettyname", prettyname)
            .build();
        *object.imp().factory.borrow_mut() = factory;
        object
    }

    pub fn factory(&self) -> Option<Factory> {
        *self.imp().factory.borrow()
    }

    /// `get_provider_preferences` from `ProviderPreferences`: an instance or
    /// API key/model setting is present.
    pub fn has_settings(&self) -> bool {
        match self.factory() {
            Some(factory) => {
                let features = factory().features();
                features.contains(dialect_providers::Features::INSTANCES)
                    || features.contains(dialect_providers::Features::API_KEY)
                    || features.contains(dialect_providers::Features::API_KEY_REQUIRED)
                    || features.contains(dialect_providers::Features::MODEL)
            }
            None => false,
        }
    }
}

/// `ProvidersListModel` for the preferences combo rows.
pub struct ProviderList {
    store: gio::ListStore,
}

impl ProviderList {
    /// `p_type` is `"translators"`, `"tts"` or `""` (all providers).
    pub fn new(p_type: &str, show_disabled: bool) -> Self {
        let entries = match p_type {
            "translators" => modules::translators(),
            "tts" => modules::tts(),
            _ => modules::modules(),
        };
        let store = gio::ListStore::new::<ProviderObject>();
        for (&name, &factory) in entries.iter() {
            let provider = factory();
            store.append(&ProviderObject::new(name, provider.prettyname(), Some(factory)));
        }
        if show_disabled && store.n_items() > 0 {
            store.insert(0, &ProviderObject::new("", &gettext("Disabled"), None));
        }
        Self { store }
    }

    pub fn model(&self) -> &gio::ListStore {
        &self.store
    }

    /// Python returns 0 when the name is not found.
    pub fn get_index_by_name(&self, name: &str) -> u32 {
        self.store
            .iter::<ProviderObject>()
            .flatten()
            .position(|item| item.name() == name)
            .unwrap_or(0) as u32
    }

    pub fn item(&self, position: u32) -> Option<ProviderObject> {
        self.store.item(position).and_then(|item| item.downcast().ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_list_matches_python_shape() {
        let list = LanguageList::new();
        list.set_langs(
            &["en".to_string(), "uk".to_string(), "zz".to_string()],
            true,
            &|code| match code {
                "en" => "English".to_string(),
                "uk" => "Ukrainian".to_string(),
                _ => String::new(),
            },
        );
        assert_eq!(list.len(), 4);
        let first: LangObject = list.model().item(0).unwrap().downcast().unwrap();
        assert_eq!(first.code(), "auto");
        let last: LangObject = list.model().item(3).unwrap().downcast().unwrap();
        assert_eq!(last.name(), "zz");
        list.set_selected("uk");
        let uk: LangObject = list.model().item(2).unwrap().downcast().unwrap();
        assert!(uk.selected());
        assert!(!last.selected());
    }

    #[test]
    fn provider_list_matches_python_order() {
        let list = ProviderList::new("translators", false);
        let names: Vec<String> = (0..list.model().n_items())
            .filter_map(|index| list.item(index).map(|item| item.name()))
            .collect();
        assert_eq!(names.first().map(String::as_str), Some("bing"));
        assert!(list.get_index_by_name("strata") > 0);
        assert_eq!(list.get_index_by_name("missing"), 0);

        let with_disabled = ProviderList::new("tts", true);
        assert_eq!(with_disabled.item(0).unwrap().name(), "");
    }

    #[test]
    fn locale_catalogs_are_bound_when_test_env_is_set() {
        let Ok(dir) = std::env::var("DIALECT_TEST_LOCALE_DIR") else {
            return;
        };
        std::env::set_var("DIALECT_LOCALEDIR", dir);
        crate::locale::init();
        assert_eq!(gettext("Copy"), "Скопіювати");
        assert_eq!(pgettext("uk", "Ukrainian"), "українська");
    }

}
