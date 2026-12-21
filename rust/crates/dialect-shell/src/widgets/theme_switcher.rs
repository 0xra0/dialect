// Copyright 2020 Manuel Genovés
// Copyright 2022 Mufeed Ali
// Copyright 2022 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/widgets/theme_switcher.py`.

use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

use gio::prelude::*;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{CompositeTemplate, TemplateChild};

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/app/drey/Dialect/widgets/theme_switcher.ui")]
    pub struct ThemeSwitcher {
        #[template_child]
        pub system: TemplateChild<gtk4::CheckButton>,
        #[template_child]
        pub light: TemplateChild<gtk4::CheckButton>,
        #[template_child]
        pub dark: TemplateChild<gtk4::CheckButton>,
        pub show_system: Cell<bool>,
        pub color_scheme: RefCell<String>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ThemeSwitcher {
        const NAME: &'static str = "ThemeSwitcher";
        type Type = super::ThemeSwitcher;
        type ParentType = gtk4::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for ThemeSwitcher {
        fn properties() -> &'static [glib::ParamSpec] {
            static PROPERTIES: OnceLock<Vec<glib::ParamSpec>> = OnceLock::new();
            PROPERTIES.get_or_init(|| {
                vec![
                    glib::ParamSpecBoolean::builder("show-system")
                        .default_value(true)
                        .build(),
                    glib::ParamSpecString::builder("selected-color-scheme").build(),
                ]
            })
        }

        fn property(&self, _id: usize, pspec: &glib::ParamSpec) -> glib::Value {
            match pspec.name() {
                "show-system" => self.show_system.get().to_value(),
                "selected-color-scheme" => self.color_scheme.borrow().to_value(),
                _ => unimplemented!("unknown property {}", pspec.name()),
            }
        }

        fn set_property(&self, _id: usize, value: &glib::Value, pspec: &glib::ParamSpec) {
            match pspec.name() {
                "show-system" => {
                    if let Ok(v) = value.get::<bool>() {
                        self.show_system.set(v);
                        self.obj().notify("show-system");
                    }
                }
                "selected-color-scheme" => {
                    if let Ok(v) = value.get::<String>() {
                        self.obj().set_selected_color_scheme(&v);
                    }
                }
                _ => unimplemented!("unknown property {}", pspec.name()),
            }
        }

        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            let settings = crate::settings::Settings::get();

            self.show_system.set(true);
            self.color_scheme
                .replace(settings.color_scheme());
            libadwaita::StyleManager::default().bind_property(
                "system-supports-color-schemes",
                &*obj,
                "show-system",
            )
            .flags(gtk4::glib::BindingFlags::SYNC_CREATE)
            .build();
        }
    }

    impl WidgetImpl for ThemeSwitcher {}
    impl BoxImpl for ThemeSwitcher {}

    #[gtk4::template_callbacks]
    impl ThemeSwitcher {
        #[template_callback(name = "_on_color_scheme_changed")]
        fn on_color_scheme_changed(button: &gtk4::CheckButton, _pspec: &glib::ParamSpec) {
            let Some(obj) = button
                .ancestor(super::ThemeSwitcher::static_type())
                .and_then(|widget| widget.downcast::<super::ThemeSwitcher>().ok())
            else {
                return;
            };
            let imp = obj.imp();
            if imp.system.is_active() {
                obj.set_selected_color_scheme("auto");
            }
            if imp.light.is_active() {
                obj.set_selected_color_scheme("light");
            }
            if imp.dark.is_active() {
                obj.set_selected_color_scheme("dark");
            }
        }
    }
}

glib::wrapper! {
    pub struct ThemeSwitcher(ObjectSubclass<imp::ThemeSwitcher>)
        @extends gtk4::Widget, gtk4::Box,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Actionable, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Accessible, gtk4::Orientable;
}

impl ThemeSwitcher {
    pub fn new() -> Self {
        let switcher: Self = glib::Object::builder().build();
        crate::settings::Settings::get()
            .gio()
            .bind("color-scheme", &switcher, "selected-color-scheme")
            .flags(gio::SettingsBindFlags::DEFAULT)
            .build();
        switcher
    }

    pub fn selected_color_scheme(&self) -> String {
        self.imp().color_scheme.borrow().clone()
    }

    /// Mirror Python's `selected_color_scheme` property setter.
    pub fn set_selected_color_scheme(&self, scheme: &str) {
        self.imp().color_scheme.replace(scheme.to_string());
        let manager = libadwaita::StyleManager::default();
        match scheme {
            "auto" => {
                self.imp().system.set_active(true);
                manager.set_color_scheme(libadwaita::ColorScheme::PreferLight);
            }
            "light" => {
                self.imp().light.set_active(true);
                manager.set_color_scheme(libadwaita::ColorScheme::ForceLight);
            }
            "dark" => {
                self.imp().dark.set_active(true);
                manager.set_color_scheme(libadwaita::ColorScheme::ForceDark);
            }
            _ => {}
        }
        self.notify("selected-color-scheme");
    }
}

impl Default for ThemeSwitcher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_scheme_selection_updates_setting_and_style() {
        if std::env::var_os("DIALECT_TEST_THEME").is_none() {
            return;
        }
        crate::test_support::with_gtk(|| {
            let settings = crate::settings::Settings::get();
            let old = settings.color_scheme();
            let switcher = ThemeSwitcher::new();

            switcher.set_selected_color_scheme("dark");
            assert_eq!(settings.color_scheme(), "dark");
            assert_eq!(switcher.selected_color_scheme(), "dark");
            assert_eq!(
                libadwaita::StyleManager::default().color_scheme(),
                libadwaita::ColorScheme::ForceDark
            );

            switcher.set_selected_color_scheme("light");
            assert_eq!(settings.color_scheme(), "light");
            assert_eq!(
                libadwaita::StyleManager::default().color_scheme(),
                libadwaita::ColorScheme::ForceLight
            );

            switcher.set_selected_color_scheme("auto");
            assert_eq!(settings.color_scheme(), "auto");
            assert_eq!(
                libadwaita::StyleManager::default().color_scheme(),
                libadwaita::ColorScheme::PreferLight
            );

            settings.set_color_scheme(&old);
        });
    }
}
