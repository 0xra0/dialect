// Copyright 2020 Mufeed Ali
// Copyright 2020 Rafael Mardojai CM
// Copyright 2023 Libretto
// SPDX-License-Identifier: GPL-3.0-or-later

//! Ports of `dialect/preferences.py` and
//! `dialect/widgets/provider_preferences.py`.

use std::cell::RefCell;

use gio::prelude::*;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{CompositeTemplate, TemplateChild};

use dialect_providers::modules;
use dialect_providers::AnyProvider;

use crate::defines::RES_PATH;
use crate::models::{gettext, ProviderList};
use crate::settings::Settings;
use crate::utils::{normalize_instance_url, normalize_strata_url};
use crate::window::DialectWindow;

// ---------------------------------------------------------------------------
// Preferences dialog
// ---------------------------------------------------------------------------

mod dialog_imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/app/drey/Dialect/preferences.ui")]
    pub struct PreferencesDialog {
        #[template_child]
        pub live_translation: TemplateChild<libadwaita::ExpanderRow>,
        #[template_child]
        pub search_provider: TemplateChild<libadwaita::SwitchRow>,
        #[template_child]
        pub translate_accel: TemplateChild<libadwaita::ComboRow>,
        #[template_child]
        pub src_auto: TemplateChild<libadwaita::SwitchRow>,
        #[template_child]
        pub translator: TemplateChild<libadwaita::ComboRow>,
        #[template_child]
        pub translator_config: TemplateChild<gtk4::Button>,
        #[template_child]
        pub tts: TemplateChild<libadwaita::ComboRow>,
        #[template_child]
        pub tts_config: TemplateChild<gtk4::Button>,
        #[template_child]
        pub custom_default_font_size: TemplateChild<libadwaita::ExpanderRow>,
        #[template_child]
        pub default_font_size: TemplateChild<libadwaita::SpinRow>,

        pub window: RefCell<Option<DialectWindow>>,
        pub translator_list: RefCell<Option<ProviderList>>,
        pub tts_list: RefCell<Option<ProviderList>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PreferencesDialog {
        const NAME: &'static str = "DialectPreferencesDialog";
        type Type = super::PreferencesDialog;
        type ParentType = libadwaita::PreferencesDialog;

        fn class_init(klass: &mut Self::Class) {
            // preferences.ui looks up ProviderObject in the ComboRow expressions.
            // GObject types register lazily, so force registration before the
            // template builder tries to resolve the type.
            crate::models::ProviderObject::static_type();
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for PreferencesDialog {}
    impl WidgetImpl for PreferencesDialog {}
    impl libadwaita::subclass::dialog::AdwDialogImpl for PreferencesDialog {}
    impl libadwaita::subclass::preferences_dialog::PreferencesDialogImpl for PreferencesDialog {}

    #[gtk4::template_callbacks]
    impl PreferencesDialog {
        fn dialog_of(widget: &gtk4::Widget) -> Option<super::PreferencesDialog> {
            widget
                .ancestor(super::PreferencesDialog::static_type())
                .and_then(|object| object.downcast::<super::PreferencesDialog>().ok())
        }

        #[template_callback(function)]
        fn is_not_true(boolean: bool) -> bool {
            !boolean
        }

        #[template_callback(name = "_switch_translator")]
        fn switch_translator(row: &libadwaita::ComboRow, _pspec: &glib::ParamSpec) {
            let Some(dialog) = Self::dialog_of(row.upcast_ref()) else { return };
            let imp = dialog.imp();
            let Some(name) = imp
                .translator_list
                .borrow()
                .as_ref()
                .and_then(|list| list.item(row.selected()))
                .map(|item| item.name())
            else {
                return;
            };
            imp.translator_config.set_sensitive(
                imp.translator_list
                    .borrow()
                    .as_ref()
                    .and_then(|list| list.item(row.selected()))
                    .map(|item| item.has_settings())
                    .unwrap_or(false),
            );
            if name != Settings::get().active_translator() {
                Settings::get().set_active_translator(&name);
            }
        }

        #[template_callback(name = "_switch_tts")]
        fn switch_tts(row: &libadwaita::ComboRow, _pspec: &glib::ParamSpec) {
            let Some(dialog) = Self::dialog_of(row.upcast_ref()) else { return };
            let imp = dialog.imp();
            let Some(name) = imp
                .tts_list
                .borrow()
                .as_ref()
                .and_then(|list| list.item(row.selected()))
                .map(|item| item.name())
            else {
                return;
            };
            imp.tts_config.set_sensitive(
                imp.tts_list
                    .borrow()
                    .as_ref()
                    .and_then(|list| list.item(row.selected()))
                    .map(|item| item.has_settings())
                    .unwrap_or(false),
            );
            if name != Settings::get().active_tts() {
                Settings::get().set_active_tts(&name);
            }
        }

        #[template_callback(name = "_provider_settings_tooltip")]
        fn provider_settings_tooltip(button: &gtk4::Button, _pspec: &glib::ParamSpec) {
            let text = if button.is_sensitive() {
                gettext("Edit Provider Settings")
            } else {
                gettext("No Settings for This Provider")
            };
            button.set_tooltip_text(Some(&text));
        }
    }
}

glib::wrapper! {
    pub struct PreferencesDialog(ObjectSubclass<dialog_imp::PreferencesDialog>)
        @extends gtk4::Widget, gtk4::Window, gtk4::Dialog, libadwaita::Dialog, libadwaita::PreferencesDialog,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Buildable, gtk4::ConstraintTarget, gtk4::Accessible;
}

impl PreferencesDialog {
    pub fn new(window: &DialectWindow) -> Self {
        let dialog: Self = glib::Object::builder().build();
        let imp = dialog.imp();
        *imp.window.borrow_mut() = Some(window.clone());
        let settings = Settings::get();

        settings
            .gio()
            .bind("live-translation", &*imp.live_translation, "enable-expansion")
            .build();
        settings
            .gio()
            .bind("sp-translation", &*imp.search_provider, "active")
            .build();
        settings
            .gio()
            .bind("translate-accel", &*imp.translate_accel, "selected")
            .build();
        settings
            .gio()
            .bind("src-auto", &*imp.src_auto, "active")
            .build();
        settings
            .gio()
            .bind("custom-default-font-size", &*imp.custom_default_font_size, "enable-expansion")
            .build();
        settings
            .gio()
            .bind("default-font-size", &*imp.default_font_size, "value")
            .build();

        let translator_list = ProviderList::new("translators", false);
        let translator_index = translator_list.get_index_by_name(&settings.active_translator());
        imp.translator.set_model(Some(translator_list.model()));
        imp.translator.set_selected(translator_index);
        imp.translator_config.set_sensitive(
            translator_list
                .item(translator_index)
                .map(|item| item.has_settings())
                .unwrap_or(false),
        );
        *imp.translator_list.borrow_mut() = Some(translator_list);

        let tts_list = ProviderList::new("tts", true);
        let tts_index = tts_list.get_index_by_name(&settings.active_tts());
        imp.tts.set_model(Some(tts_list.model()));
        imp.tts.set_selected(tts_index);
        imp.tts_config.set_sensitive(
            tts_list
                .item(tts_index)
                .map(|item| item.has_settings())
                .unwrap_or(false),
        );
        *imp.tts_list.borrow_mut() = Some(tts_list);

        imp.translator_config.connect_clicked(glib::clone!(
            #[weak(rename_to = dialog)]
            dialog,
            move |_| dialog.open_provider("trans")
        ));
        imp.tts_config.connect_clicked(glib::clone!(
            #[weak(rename_to = dialog)]
            dialog,
            move |_| dialog.open_provider("tts")
        ));

        if std::env::var("XDG_CURRENT_DESKTOP").as_deref() != Ok("GNOME") {
            imp.search_provider.set_visible(false);
        }

        imp.custom_default_font_size
            .connect_notify_local(Some("enable-expansion"), glib::clone!(
                #[weak(rename_to = dialog)]
                dialog,
                move |row, _| dialog.custom_font_size_switch(row.enables_expansion())
            ));
        imp.default_font_size.adjustment().connect_value_changed(glib::clone!(
            #[weak(rename_to = dialog)]
            dialog,
            move |adjustment| {
                let size = adjustment.value() as i32;
                Settings::get().set_default_font_size(size);
                if let Some(window) = dialog.imp().window.borrow().as_ref() {
                    window.set_font_size(size);
                }
            }
        ));

        dialog
    }

    fn open_provider(&self, scope: &str) {
        let Some(window) = self.imp().window.borrow().clone() else { return };
        let page = ProviderPreferences::new(scope, self, &window);
        self.push_subpage(&page);
    }

    fn custom_font_size_switch(&self, enabled: bool) {
        let window_ref = self.imp().window.borrow();
        let Some(window) = window_ref.as_ref() else { return };
        let system_size = Settings::get().system_font_size();
        if enabled {
            let size = Settings::get().default_font_size();
            if size == 0 {
                Settings::get().set_default_font_size(system_size);
                self.imp().default_font_size.set_value(system_size as f64);
                window.set_font_size(system_size);
            } else {
                window.set_font_size(size);
            }
        } else {
            window.set_font_size(system_size);
            self.imp()
                .custom_default_font_size
                .set_enable_expansion(false);
        }
    }

    #[allow(dead_code)]
    fn resource_path() -> &'static str {
        RES_PATH
    }
}

// ---------------------------------------------------------------------------
// Provider preferences subpage
// ---------------------------------------------------------------------------

mod page_imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/app/drey/Dialect/widgets/provider_preferences.ui")]
    pub struct ProviderPreferences {
        #[template_child]
        pub title: TemplateChild<libadwaita::WindowTitle>,
        #[template_child]
        pub page: TemplateChild<libadwaita::PreferencesPage>,
        #[template_child]
        pub instance_entry: TemplateChild<libadwaita::EntryRow>,
        #[template_child]
        pub instance_stack: TemplateChild<gtk4::Stack>,
        #[template_child]
        pub instance_reset: TemplateChild<gtk4::Button>,
        #[template_child]
        pub model_entry: TemplateChild<libadwaita::EntryRow>,
        #[template_child]
        pub model_stack: TemplateChild<gtk4::Stack>,
        #[template_child]
        pub model_reset: TemplateChild<gtk4::Button>,
        #[template_child]
        pub thinking_switch: TemplateChild<libadwaita::SwitchRow>,
        #[template_child(id = "api_key_entry")]
        pub key_entry: TemplateChild<libadwaita::EntryRow>,
        #[template_child(id = "api_key_stack")]
        pub key_stack: TemplateChild<gtk4::Stack>,
        #[template_child(id = "api_key_reset")]
        pub key_reset: TemplateChild<gtk4::Button>,
        #[template_child]
        pub api_usage_group: TemplateChild<libadwaita::PreferencesGroup>,
        #[template_child]
        pub api_usage: TemplateChild<gtk4::LevelBar>,
        #[template_child]
        pub api_usage_label: TemplateChild<gtk4::Label>,

        pub provider: RefCell<Option<AnyProvider>>,
        pub dialog: RefCell<Option<PreferencesDialog>>,
        pub scope: RefCell<String>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ProviderPreferences {
        const NAME: &'static str = "ProviderPreferences";
        type Type = super::ProviderPreferences;
        type ParentType = libadwaita::NavigationPage;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for ProviderPreferences {}
    impl WidgetImpl for ProviderPreferences {}
    impl libadwaita::subclass::navigation_page::NavigationPageImpl for ProviderPreferences {}

    #[gtk4::template_callbacks]
    impl ProviderPreferences {
        fn page_of(widget: &gtk4::Widget) -> Option<super::ProviderPreferences> {
            widget
                .ancestor(super::ProviderPreferences::static_type())
                .and_then(|object| object.downcast::<super::ProviderPreferences>().ok())
        }

        #[template_callback(name = "_on_instance_apply")]
        fn on_instance_apply(_entry: &libadwaita::EntryRow) {
            if let Some(page) = Self::page_of(_entry.upcast_ref()) {
                page.apply_instance();
            }
        }

        #[template_callback(name = "_on_instance_changed")]
        fn on_instance_changed(entry: &libadwaita::EntryRow, _pspec: &glib::ParamSpec) {
            let Some(page) = Self::page_of(entry.upcast_ref()) else { return };
            let imp = page.imp();
            let binding = imp.provider.borrow();
            let Some(provider) = binding.as_ref() else { return };
            let same = entry.text().to_string() == provider.instance_url();
            imp.key_entry.set_show_apply_button(!same);
        }

        #[template_callback(name = "_on_reset_instance")]
        fn on_reset_instance(button: &gtk4::Button) {
            let Some(page) = Self::page_of(button.upcast_ref()) else { return };
            let imp = page.imp();
            let mut binding = imp.provider.borrow_mut();
            let Some(provider) = binding.as_mut() else { return };
            if provider.instance_url() != provider.defaults().instance_url {
                provider.reset_instance_url();
            }
            imp.key_entry.remove_css_class("error");
            imp.key_entry.set_text(&provider.instance_url());
        }

        #[template_callback(name = "_on_model_apply")]
        fn on_model_apply(entry: &libadwaita::EntryRow) {
            if let Some(page) = Self::page_of(entry.upcast_ref()) {
                page.apply_model();
            }
        }

        #[template_callback(name = "_on_model_changed")]
        fn on_model_changed(entry: &libadwaita::EntryRow, _pspec: &glib::ParamSpec) {
            let Some(page) = Self::page_of(entry.upcast_ref()) else { return };
            let imp = page.imp();
            let binding = imp.provider.borrow();
            let Some(provider) = binding.as_ref() else { return };
            let changed = entry.text().trim() != provider.model();
            imp.model_entry.set_show_apply_button(changed);
        }

        #[template_callback(name = "_on_reset_model")]
        fn on_reset_model(button: &gtk4::Button) {
            let Some(page) = Self::page_of(button.upcast_ref()) else { return };
            let imp = page.imp();
            let mut binding = imp.provider.borrow_mut();
            let Some(provider) = binding.as_mut() else { return };
            provider.reset_model();
            imp.model_entry.remove_css_class("error");
            imp.model_entry.set_text(&provider.model());
        }

        #[template_callback(name = "_on_api_key_apply")]
        fn on_api_key_apply(entry: &libadwaita::EntryRow) {
            if let Some(page) = Self::page_of(entry.upcast_ref()) {
                page.apply_api_key();
            }
        }

        #[template_callback(name = "_on_reset_api_key")]
        fn on_reset_api_key(button: &gtk4::Button) {
            let Some(page) = Self::page_of(button.upcast_ref()) else { return };
            let imp = page.imp();
            let mut binding = imp.provider.borrow_mut();
            let Some(provider) = binding.as_mut() else { return };
            if provider.api_key() != provider.defaults().api_key {
                provider.reset_api_key();
            }
            imp.key_entry.remove_css_class("error");
            imp.key_entry.set_text(&provider.api_key());
        }
    }
}

glib::wrapper! {
    pub struct ProviderPreferences(ObjectSubclass<page_imp::ProviderPreferences>)
        @extends gtk4::Widget, libadwaita::NavigationPage,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Buildable, gtk4::ConstraintTarget, gtk4::Accessible;
}

impl ProviderPreferences {
    pub fn new(scope: &str, dialog: &PreferencesDialog, window: &DialectWindow) -> Self {
        let page: Self = glib::Object::builder().build();
        let imp = page.imp();
        *imp.scope.borrow_mut() = scope.to_string();
        *imp.dialog.borrow_mut() = Some(dialog.clone());
        let name = if scope == "tts" {
            Settings::get().active_tts()
        } else {
            Settings::get().active_translator()
        };
        let provider = modules::modules()
            .get(name.as_str())
            .map(|factory| factory())
            .unwrap_or_else(|| modules::modules()["google"]());
        imp.title.set_subtitle(provider.prettyname());

        imp.instance_entry.set_visible(provider.supports_instances());
        imp.model_entry.set_visible(provider.supports_model());
        imp.key_entry.set_visible(provider.supports_api_key());
        imp.thinking_switch.set_visible(provider.supports_thinking());
        imp.instance_entry.set_text(&provider.instance_url());
        imp.model_entry.set_text(&provider.model());
        imp.key_entry.set_text(&provider.api_key());

        if provider.supports_thinking() {
            provider
                .settings()
                .gio()
                .bind("thinking", &*imp.thinking_switch, "active")
                .build();
        }
        let supports_api_usage = provider.supports_api_usage();
        *imp.provider.borrow_mut() = Some(provider);

        if supports_api_usage {
            page.load_api_usage();
        }

        let _ = window;
        page
    }

    /// Port of `ProviderPreferences._load_api_usage`.
    fn load_api_usage(&self) {
        let page = self.clone();
        glib::spawn_future_local(async move {
            let imp = page.imp();
            let mut provider = match imp.provider.borrow_mut().take() {
                Some(provider) => provider,
                None => return,
            };
            let result = provider.api_char_usage().await;
            imp.provider.replace(Some(provider));

            match result {
                Ok((usage, limit)) if limit > 0 => {
                    imp.api_usage.set_value(usage as f64 / limit as f64);
                    imp.api_usage_label
                        .set_label(&format!("{usage} of {limit} characters"));
                    imp.api_usage_group.set_visible(true);
                }
                Ok(_) => log::warn!("Provider returned a non-positive character limit"),
                Err(err) => log::error!("{err}"),
            }
        });
    }

    fn toast(&self, message: &str) {
        if let Some(dialog) = self.imp().dialog.borrow().as_ref() {
            dialog.add_toast(libadwaita::Toast::builder().title(message).build());
        }
    }

    fn set_busy(&self, busy: bool, stack: &gtk4::Stack) {
        let imp = self.imp();
        imp.instance_entry.set_sensitive(!busy);
        imp.model_entry.set_sensitive(!busy);
        imp.key_entry.set_sensitive(!busy);
        stack.set_visible_child_name(if busy { "spinner" } else { "reset" });
    }

    fn apply_instance(&self) {
        let imp = self.imp();
        let binding = imp.provider.borrow();
        let Some(provider) = binding.as_ref() else { return };
        let old_value = provider.instance_url();
        let value = imp.instance_entry.text().to_string();
        let new_value = if provider.name() == "strata" {
            normalize_strata_url(&value)
        } else {
            normalize_instance_url(&value)
        };
        if new_value == old_value {
            imp.instance_entry.remove_css_class("error");
            return;
        }
        let name = provider.name().to_string();
        let pretty = provider.prettyname().to_string();
        self.set_busy(true, &imp.instance_stack);
        let page = self.clone();
        glib::spawn_future_local(async move {
            let mut provider = page.imp().provider.borrow_mut().take().expect("provider");
            let result = provider.validate_instance(&new_value).await;
            match result {
                Ok(true) => {
                    provider.set_instance_url(&new_value);
                    provider.reset_src_langs();
                    provider.reset_dest_langs();
                    page.imp().instance_entry.remove_css_class("error");
                    page.imp().instance_entry.set_text(&provider.instance_url());
                    let _ = name;
                }
                Ok(false) => {
                    page.imp().instance_entry.add_css_class("error");
                    let text = gettext("Not a valid {provider} instance")
                        .replace("{provider}", &pretty);
                    page.toast(&text);
                }
                Err(err) => {
                    log::error!("{err}");
                    page.toast(&gettext("Failed validating instance, check for network issues"));
                }
            }
            page.imp().provider.replace(Some(provider));
            page.set_busy(false, &page.imp().instance_stack);
        });
    }

    fn apply_model(&self) {
        let imp = self.imp();
        let binding = imp.provider.borrow();
        let Some(provider) = binding.as_ref() else { return };
        let old_value = provider.model();
        let new_value = imp.model_entry.text().trim().to_string();
        if new_value == old_value {
            imp.model_entry.remove_css_class("error");
            return;
        }
        let pretty = provider.prettyname().to_string();
        self.set_busy(true, &imp.model_stack);
        let page = self.clone();
        glib::spawn_future_local(async move {
            let mut provider = page.imp().provider.borrow_mut().take().expect("provider");
            let result = if new_value.is_empty() {
                Ok(true)
            } else {
                provider.validate_model(&new_value).await
            };
            match result {
                Ok(true) => {
                    provider.set_model(&new_value);
                    page.imp().model_entry.remove_css_class("error");
                    page.imp().model_entry.set_text(&provider.model());
                }
                Ok(false) => {
                    page.imp().model_entry.add_css_class("error");
                    page.toast(
                        &gettext("Model is not available in {provider}").replace("{provider}", &pretty),
                    );
                }
                Err(err) => {
                    log::error!("{err}");
                    page.toast(&gettext("Failed validating model, check provider connection"));
                }
            }
            page.imp().provider.replace(Some(provider));
            page.set_busy(false, &page.imp().model_stack);
        });
    }

    fn apply_api_key(&self) {
        let imp = self.imp();
        let binding = imp.provider.borrow();
        let Some(provider) = binding.as_ref() else { return };
        let old_value = provider.api_key();
        let new_value = imp.key_entry.text().to_string();
        if new_value == old_value {
            imp.key_entry.remove_css_class("error");
            return;
        }
        let pretty = provider.prettyname().to_string();
        self.set_busy(true, &imp.key_stack);
        let page = self.clone();
        glib::spawn_future_local(async move {
            let mut provider = page.imp().provider.borrow_mut().take().expect("provider");
            let result = provider.validate_api_key(&new_value).await;
            match result {
                Ok(true) => {
                    provider.set_api_key(&new_value);
                    page.imp().key_entry.remove_css_class("error");
                    page.imp().key_entry.set_text(&provider.api_key());
                }
                Ok(false) => {
                    page.imp().key_entry.add_css_class("error");
                    page.toast(
                        &gettext("Not a valid {provider} API key").replace("{provider}", &pretty),
                    );
                }
                Err(err) => {
                    log::error!("{err}");
                    page.toast(&gettext("Failed validating API key, check for network issues"));
                }
            }
            page.imp().provider.replace(Some(provider));
            page.set_busy(false, &page.imp().key_stack);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_template_builds_with_provider_objects() {
        if gtk4::init().is_err() {
            // Headless environments without a display can skip this UI test.
            return;
        }
        crate::settings::ensure_schema_env();
        gio::resources_register_include!("dialect.gresource").unwrap();
        let dialog: PreferencesDialog = glib::Object::builder().build();
        // Constructor succeeding means GTK resolved ProviderObject and all
        // template children on the preferences page.
        assert!(!dialog.imp().translator.title().is_empty());

        let page: ProviderPreferences = glib::Object::builder().build();
        assert!(!page.imp().instance_entry.title().is_empty());
    }
}
