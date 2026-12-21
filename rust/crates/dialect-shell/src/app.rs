// Copyright 2020 gi-lom
// Copyright 2020 Mufeed Ali
// Copyright 2020 Rafael Mardojai CM
// Copyright 2023 Libretto
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/main.py`.

use std::cell::RefCell;
use std::collections::HashMap;

use gio::prelude::*;
use gtk4::glib;
use gtk4::prelude::*;
use libadwaita::prelude::AdwDialogExt;
use gtk4::subclass::prelude::*;

use dialect_providers::modules::strata::StrataProvider;
use dialect_providers::Provider as _;

use crate::defines::{APP_ID, RES_PATH, VERSION};
use crate::models::gettext;
use crate::settings::Settings;
use crate::window::DialectWindow;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct DialectApplication {
        pub window: RefCell<Option<DialectWindow>>,
        pub argv: RefCell<HashMap<String, String>>,
        pub strata_preload_key: RefCell<Option<(String, String)>>,
        pub preferences_dialog: RefCell<Option<crate::preferences::PreferencesDialog>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DialectApplication {
        const NAME: &'static str = "DialectApplication";
        type Type = super::DialectApplication;
        type ParentType = libadwaita::Application;
    }

    impl ObjectImpl for DialectApplication {
        fn constructed(&self) {
            self.parent_constructed();
            let app = self.obj();
            app.set_application_id(Some(APP_ID));
            gtk4::prelude::ApplicationExt::set_resource_base_path(app.upcast_ref::<gtk4::Application>(), Some(RES_PATH));
            app.set_flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE);

            app.add_main_option(
                "selection",
                glib::Char(b'n' as i8),
                glib::OptionFlags::NONE,
                glib::OptionArg::None,
                "Translate text from the primary clipboard",
                None,
            );
            app.add_main_option(
                "text",
                glib::Char(b't' as i8),
                glib::OptionFlags::NONE,
                glib::OptionArg::String,
                "Text to translate",
                None,
            );
            app.add_main_option(
                "src",
                glib::Char(b's' as i8),
                glib::OptionFlags::NONE,
                glib::OptionArg::String,
                "Source lang code",
                None,
            );
            app.add_main_option(
                "dest",
                glib::Char(b'd' as i8),
                glib::OptionFlags::NONE,
                glib::OptionArg::String,
                "Destination lang code",
                None,
            );
            app.setup_actions();
        }
    }

    impl ApplicationImpl for DialectApplication {
        fn startup(&self) {
            self.parent_startup();
            if let Err(err) = gstreamer::init() {
                log::error!("Failed to initialize GStreamer: {err}");
            }
            self.obj().start_strata_preload(false);
        }

        fn activate(&self) {
            let app = self.obj();
            let window = self.window.borrow().clone().unwrap_or_else(|| DialectWindow::new(app.upcast_ref()));
            *self.window.borrow_mut() = Some(window.clone());
            if !window.translator_loading() {
                app.process_command_line();
            }
            window.present();
        }

        fn command_line(&self, command_line: &gio::ApplicationCommandLine) -> glib::ExitCode {
            let dict = command_line.options_dict();
            let mut argv = HashMap::new();
            for key in ["selection", "text", "src", "dest"].iter() {
                if dict.contains(key) {
                    if *key == "selection" {
                        argv.insert(key.to_string(), String::new());
                    } else if let Ok(Some(value)) = dict.lookup::<String>(key) {
                        argv.insert(key.to_string(), value);
                    }
                }
            }
            *self.argv.borrow_mut() = argv;
            self.obj().activate();
            glib::ExitCode::SUCCESS
        }
    }

    impl gtk4::subclass::application::GtkApplicationImpl for DialectApplication {}
    impl libadwaita::subclass::application::AdwApplicationImpl for DialectApplication {}
}

glib::wrapper! {
    pub struct DialectApplication(ObjectSubclass<imp::DialectApplication>)
        @extends gio::Application, gtk4::Application, libadwaita::Application,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl DialectApplication {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    fn setup_actions(&self) {
        let settings = Settings::get();
        let pronunciation = gio::SimpleAction::new_stateful(
            "pronunciation",
            None,
            &settings.show_pronunciation_variant(),
        );
        pronunciation.connect_change_state(glib::clone!(
            #[weak]
            settings,
            move |action, value| {
                if let Some(value) = value {
                    action.set_state(value);
                    if let Some(enabled) = value.get::<bool>() {
                        settings.set_show_pronunciation(enabled);
                    }
                }
            }
        ));
        self.add_action(&pronunciation);

        let window = self.clone();
        let preferences = gio::SimpleAction::new("preferences", None);
        preferences.connect_activate(move |_, _| window.show_preferences());
        self.add_action(&preferences);

        let app = self.clone();
        let about = gio::SimpleAction::new("about", None);
        about.connect_activate(move |_, _| app.show_about());
        self.add_action(&about);

        let quit = gio::SimpleAction::new("quit", None);
        quit.connect_activate(glib::clone!(
            #[weak(rename_to = app)]
            self,
            move |_, _| app.quit()
        ));
        self.add_action(&quit);

        self.set_accels_for_action("app.pronunciation", &["<Primary>P"]);
        self.set_accels_for_action("app.preferences", &["<Primary>comma"]);
        self.set_accels_for_action("app.quit", &["<Primary>Q"]);
        self.set_accels_for_action("win.back", &["<Alt>Left"]);
        self.set_accels_for_action("win.forward", &["<Alt>Right"]);
        self.set_accels_for_action("win.switch", &["<Primary>S"]);
        self.set_accels_for_action("win.from", &["<Primary>F"]);
        self.set_accels_for_action("win.to", &["<Primary>T"]);
        self.set_accels_for_action("win.clear", &["<Primary>D"]);
        self.set_accels_for_action("win.font-size-inc", &["<Primary>plus", "<Primary>KP_Add"]);
        self.set_accels_for_action("win.font-size-dec", &["<Primary>minus", "<Primary>KP_Subtract"]);
        self.set_accels_for_action("win.paste", &["<Primary><Shift>V"]);
        self.set_accels_for_action("win.copy", &["<Primary><Shift>C"]);
        self.set_accels_for_action("win.listen-dest", &["<Primary>L"]);
        self.set_accels_for_action("win.translate-file", &["<Primary>O"]);
        self.set_accels_for_action("win.listen-src", &["<Primary><Shift>L"]);
        self.set_accels_for_action("win.show-help-overlay", &["<Primary>question"]);
    }

    pub fn start_strata_preload(&self, force: bool) {
        let settings = Settings::get();
        if settings.active_translator() != "strata" {
            return;
        }
        let provider = StrataProvider::new();
        let key = (provider.instance_url(), provider.model());
        if !force && self.imp().strata_preload_key.borrow().as_ref() == Some(&key) {
            return;
        }
        *self.imp().strata_preload_key.borrow_mut() = Some(key.clone());

        let app = self.clone();
        glib::spawn_future_local(async move {
            match provider.preload().await {
                Ok(_) => log::info!("Strata backend ready: {}", key.0),
                Err(err) => {
                    log::warn!("Strata background preload failed: {err}");
                    if app.imp().strata_preload_key.borrow().as_ref() == Some(&key) {
                        *app.imp().strata_preload_key.borrow_mut() = None;
                    }
                }
            }
        });
    }

    fn process_command_line(&self) {
        let argv = std::mem::take(&mut *self.imp().argv.borrow_mut());
        if argv.is_empty() {
            return;
        }
        let text = argv.get("text").cloned().unwrap_or_default();
        let src = argv.get("src").cloned();
        let dest = argv.get("dest").cloned();
        let Some(window) = self.imp().window.borrow().clone() else { return };
        if text.is_empty() && argv.contains_key("selection") {
            window.queue_selection_translation(src, dest);
        } else if !text.is_empty() {
            window.translate(&text, src.as_deref(), dest.as_deref());
        }
    }

    fn show_preferences(&self) {
        let Some(window) = self.imp().window.borrow().clone() else { return };
        let dialog = crate::preferences::PreferencesDialog::new(&window);
        let app_weak = self.downgrade();
        dialog.connect_closed(move |_| {
            if let Some(app) = app_weak.upgrade() {
                *app.imp().preferences_dialog.borrow_mut() = None;
            }
        });
        *self.imp().preferences_dialog.borrow_mut() = Some(dialog.clone());
        libadwaita::prelude::AdwDialogExt::present(&dialog, Some(window.upcast_ref::<gtk4::Widget>()));
    }

    fn show_about(&self) {
        let window = self.imp().window.borrow().clone();
        let about = libadwaita::AboutDialog::from_appdata(
            &format!("{RES_PATH}/appdata.xml"),
            Some(VERSION),
        );
        about.set_version(VERSION);
        about.set_comments(&gettext("A translation app for GNOME."));
        about.set_copyright(&gettext("Copyright 2020–2024 The Dialect Authors"));
        about.set_developers(&[
            "Mufeed Ali",
            "Rafael Mardojai CM http://rafaelmardojai.com",
            "Libretto",
        ]);
        about.set_translator_credits(&gettext("translator-credits"));
        about.add_link(&gettext("Donate"), "https://opencollective.com/dialect");
        AdwDialogExt::present(&about, window.as_ref().map(|w| w.upcast_ref::<gtk4::Widget>()));
    }

    /// Called by the window when the translator finishes loading, matching
    /// the Python `notify::translator-loading` handler.
    pub fn process_pending_command_line(&self) {
        self.process_command_line();
    }
}

impl Default for DialectApplication {
    fn default() -> Self {
        Self::new()
    }
}
