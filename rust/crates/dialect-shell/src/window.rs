// Copyright 2020 gi-lom
// Copyright 2020 Mufeed Ali
// Copyright 2020 Rafael Mardojai CM
// Copyright 2023 Libretto
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/window.py`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gio::prelude::*;
use gstreamer::prelude::*;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{CompositeTemplate, TemplateChild};

use dialect_documents::{load_document, translated_filename, StructuredDocument};
use dialect_providers::modules;
use dialect_providers::{AnyProvider, Translation, TranslationRequest};
use dialect_session::ProviderError;

use crate::defines::{APP_ID, PROFILE, TRANS_NUMBER};
use crate::document_flow;
use crate::models::{gettext, LanguageList};
use crate::settings::Settings;
use crate::utils::{find_item_match, first_exclude, remember_lang};
use crate::widgets::{LangSelector, SpeechButton, TextView, ThemeSwitcher};

#[derive(Clone, Debug)]
pub struct OngoingSpeech {
    text: String,
    lang: String,
    called_from: &'static str,
}

#[derive(Clone, Debug)]
struct NotificationAction {
    label: String,
    name: String,
}

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate, glib::Properties)]
    #[template(resource = "/app/drey/Dialect/window.ui")]
    #[properties(wrapper_type = super::DialectWindow)]
    pub struct DialectWindow {
        #[template_child]
        pub menu_btn: TemplateChild<gtk4::MenuButton>,
        #[template_child]
        pub main_stack: TemplateChild<gtk4::Stack>,
        #[template_child]
        pub error_page: TemplateChild<libadwaita::StatusPage>,
        #[template_child]
        pub translator_box: TemplateChild<gtk4::Box>,
        #[template_child]
        pub key_page: TemplateChild<libadwaita::StatusPage>,
        #[template_child]
        pub rmv_key_btn: TemplateChild<gtk4::Button>,
        #[template_child]
        pub langs_button_box: TemplateChild<gtk4::Box>,
        #[template_child]
        pub switch_btn: TemplateChild<gtk4::Button>,
        #[template_child]
        pub src_lang_selector: TemplateChild<LangSelector>,
        #[template_child]
        pub dest_lang_selector: TemplateChild<LangSelector>,
        #[template_child]
        pub return_btn: TemplateChild<gtk4::Button>,
        #[template_child]
        pub forward_btn: TemplateChild<gtk4::Button>,
        #[template_child]
        pub src_pron_revealer: TemplateChild<gtk4::Revealer>,
        #[template_child]
        pub src_pron_label: TemplateChild<gtk4::Label>,
        #[template_child]
        pub mistakes: TemplateChild<gtk4::Revealer>,
        #[template_child]
        pub mistakes_label: TemplateChild<gtk4::Label>,
        #[template_child]
        pub char_counter: TemplateChild<gtk4::Label>,
        #[template_child]
        pub src_text: TemplateChild<TextView>,
        #[template_child]
        pub clear_btn: TemplateChild<gtk4::Button>,
        #[template_child]
        pub paste_btn: TemplateChild<gtk4::Button>,
        #[template_child]
        pub src_speech_btn: TemplateChild<SpeechButton>,
        #[template_child]
        pub translate_btn: TemplateChild<gtk4::Button>,
        #[template_child]
        pub dest_box: TemplateChild<gtk4::Box>,
        #[template_child]
        pub dest_pron_revealer: TemplateChild<gtk4::Revealer>,
        #[template_child]
        pub dest_pron_label: TemplateChild<gtk4::Label>,
        #[template_child]
        pub dest_text: TemplateChild<TextView>,
        #[template_child]
        pub dest_toolbar_stack: TemplateChild<gtk4::Stack>,
        #[template_child]
        pub trans_spinner: TemplateChild<libadwaita::Spinner>,
        #[template_child]
        pub trans_warning: TemplateChild<gtk4::Image>,
        #[template_child]
        pub edit_btn: TemplateChild<gtk4::Button>,
        #[template_child]
        pub copy_btn: TemplateChild<gtk4::Button>,
        #[template_child]
        pub dest_speech_btn: TemplateChild<SpeechButton>,
        #[template_child]
        pub toast_overlay: TemplateChild<libadwaita::ToastOverlay>,
        #[template_child]
        pub win_key_ctrlr: TemplateChild<gtk4::EventControllerKey>,

        #[property(get, set)]
        pub translator_loading: Cell<bool>,
        #[property(get, set)]
        pub selection_translation_queued: Cell<bool>,

        pub translator: Rc<RefCell<Option<AnyProvider>>>,
        pub tts: Rc<RefCell<Option<AnyProvider>>>,
        pub speech_provider_failed: Cell<bool>,
        pub current_speech: RefCell<Option<OngoingSpeech>>,
        pub speech_loading: Cell<bool>,
        pub player: RefCell<Option<gstreamer::Element>>,
        pub bus_watch: RefCell<Option<gstreamer::bus::BusWatchGuard>>,
        pub spell_checker: RefCell<Option<libspelling::Checker>>,
        pub spell_adapter: RefCell<Option<libspelling::TextBufferAdapter>>,

        pub src_lang_model: LanguageList,
        pub src_recent_lang_model: LanguageList,
        pub dest_lang_model: LanguageList,
        pub dest_recent_lang_model: LanguageList,
        pub src_langs: RefCell<Vec<String>>,
        pub dest_langs: RefCell<Vec<String>>,
        pub current_history: Cell<usize>,

        pub selection_translation_langs: RefCell<(Option<String>, Option<String>)>,
        pub next_translation: RefCell<Option<TranslationRequest>>,
        pub translation_loading: Cell<bool>,
        pub document_translation_loading: Cell<bool>,
        pub before_suggest: RefCell<Option<String>>,
        pub toast: RefCell<Option<libadwaita::Toast>>,
        pub document: RefCell<Option<StructuredDocument>>,
        pub spell_checker_languages: RefCell<std::collections::HashMap<String, Vec<String>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DialectWindow {
        const NAME: &'static str = "DialectWindow";
        type Type = super::DialectWindow;
        type ParentType = libadwaita::ApplicationWindow;

        fn class_init(klass: &mut Self::Class) {
            // Register the custom widget types before the template is built.
            LangSelector::static_type();
            SpeechButton::static_type();
            TextView::static_type();
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for DialectWindow {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().setup();
        }
    }

    impl WidgetImpl for DialectWindow {}
    impl gtk4::subclass::application_window::ApplicationWindowImpl for DialectWindow {}
    impl gtk4::subclass::window::WindowImpl for DialectWindow {}
    impl libadwaita::subclass::window::AdwWindowImpl for DialectWindow {}
    impl libadwaita::subclass::application_window::AdwApplicationWindowImpl for DialectWindow {}
}

glib::wrapper! {
    pub struct DialectWindow(ObjectSubclass<imp::DialectWindow>)
        @extends gtk4::Widget, gtk4::Window, gtk4::ApplicationWindow,
                  libadwaita::Window, libadwaita::ApplicationWindow,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Buildable, gtk4::ConstraintTarget,
                    gtk4::Accessible, gtk4::Native, gtk4::Root, gtk4::ShortcutManager;
}

impl DialectWindow {
    pub fn new(app: &gtk4::Application) -> Self {
        let settings = Settings::get();
        let (width, height) = settings.window_size();
        glib::Object::builder()
            .property("application", app)
            .property("title", gettext("Dialect"))
            .property("default-width", width.max(360))
            .property("default-height", height.max(320))
            .build()
    }

    fn setup(&self) {
        self.set_icon_name(Some(APP_ID));
        if PROFILE == "Devel" {
            self.add_css_class("devel");
        }

        let theme_switcher = ThemeSwitcher::new();
        if let Some(menu) = self.imp().menu_btn.popover() {
            if let Ok(menu) = menu.downcast::<gtk4::PopoverMenu>() {
                menu.add_child(&theme_switcher, "theme");
            }
        }

        self.connect_unrealize(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_| window.save_settings()
        ));

        self.setup_actions();
        self.setup_selectors();
        self.setup_translation();
        self.setup_player();
        self.setup_spell_checking();

        self.load_translator();
        self.load_tts();

        Settings::get().connect_provider_changed(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |kind, _name| window.reload_provider(kind)
        ));

        self.imp().src_text.bind_property("font-size", &*self.imp().dest_text, "font-size")
            .flags(glib::BindingFlags::BIDIRECTIONAL)
            .build();
        let settings = Settings::get();
        if settings.custom_default_font_size() {
            self.set_font_size(settings.default_font_size());
        }
        self.imp().src_text.set_activate_mod(settings.translate_accel_value() == 0);
    }

    fn setup_actions(&self) {
        let actions: &[(&str, bool)] = &[
            ("back", false),
            ("forward", false),
            ("clear", false),
            ("copy", false),
            ("listen-dest", false),
            ("suggest", false),
            ("listen-src", false),
            ("translation", false),
        ];
        for &(name, enabled) in actions {
            let action = gio::SimpleAction::new(name, None);
            action.set_enabled(enabled);
            self.add_action(&action);
        }
        for name in [
            "switch", "from", "to", "font-size-inc", "font-size-dec", "paste",
            "suggest-ok", "suggest-cancel", "translate-file", "show-help-overlay",
        ] {
            self.add_action(&gio::SimpleAction::new(name, None));
        }

        self.connect_action("back", Self::on_back_action);
        self.connect_action("forward", Self::on_forward_action);
        self.connect_action("switch", Self::on_switch_action);
        self.connect_action("from", |window| window.imp().src_lang_selector.popup());
        self.connect_action("to", |window| window.imp().dest_lang_selector.popup());
        self.connect_action("clear", |window| {
            window.imp().src_text.buffer().set_text("");
            window.imp().src_text.buffer().emit_by_name::<()>("end-user-action", &[]);
        });
        self.connect_action("font-size-inc", |window| window.imp().src_text.font_size_inc());
        self.connect_action("font-size-dec", |window| window.imp().src_text.font_size_dec());
        self.connect_action("paste", Self::on_paste_action);
        self.connect_action("copy", Self::on_copy_action);
        self.connect_action("listen-src", Self::on_src_listen_action);
        self.connect_action("listen-dest", Self::on_dest_listen_action);
        self.connect_action("suggest", Self::on_suggest_action);
        self.connect_action("suggest-ok", Self::on_suggest_ok_action);
        self.connect_action("suggest-cancel", |window| window.on_suggest_cancel());
        self.connect_action("translation", |window| window.on_translation());
        self.connect_action("translate-file", |window| window.on_translate_file_action());
        self.connect_action("show-help-overlay", |window| {
            let shortcuts = crate::shortcuts::ShortcutsWindow::new();
            shortcuts.show_for(window.upcast_ref());
        });
    }

    fn connect_action<F>(&self, name: &str, callback: F)
    where
        F: Fn(&Self) + 'static,
    {
        if let Some(action) = self.lookup_action(name).and_then(|a| a.downcast::<gio::SimpleAction>().ok()) {
            action.connect_activate(glib::clone!(
                #[weak(rename_to = window)]
                self,
                move |_, _| callback(&window)
            ));
        }
    }

    fn set_action_enabled(&self, name: &str, enabled: bool) {
        if let Some(action) = self.lookup_action(name) {
            if let Some(simple) = action.downcast_ref::<gio::SimpleAction>() {
                simple.set_enabled(enabled);
            }
        }
    }

    fn setup_player(&self) {
        let player = match gstreamer::ElementFactory::make("playbin").name("player").build() {
            Ok(player) => player,
            Err(err) => {
                log::warn!("Text-to-speech playback unavailable: {err}");
                return;
            }
        };
        if let Some(bus) = player.bus() {
            let window = self.downgrade();
            match bus.add_watch_local(move |_bus, message| {
                match message.type_() {
                    gstreamer::MessageType::Eos => {}
                    gstreamer::MessageType::Error => {
                        log::warn!("Error while playing speech: {:?}", message.structure());
                    }
                    _ => return glib::ControlFlow::Continue,
                }
                if let Some(window) = window.upgrade() {
                    window.speech_reset(true);
                }
                glib::ControlFlow::Continue
            }) {
                Ok(guard) => *self.imp().bus_watch.borrow_mut() = Some(guard),
                Err(err) => log::warn!("Could not watch playback bus: {err}"),
            }
        }
        self.imp().player.replace(Some(player));
    }

    fn setup_selectors(&self) {
        let imp = self.imp();
        imp.src_lang_selector.bind_models(&imp.src_lang_model, &imp.src_recent_lang_model);
        imp.dest_lang_selector.bind_models(&imp.dest_lang_model, &imp.dest_recent_lang_model);

        imp.src_lang_selector.connect_user_selection_changed(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_| window.on_translation()
        ));
        imp.dest_lang_selector.connect_user_selection_changed(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_| window.on_translation()
        ));
    }

    fn setup_translation(&self) {
        let imp = self.imp();
        imp.src_text.buffer().connect_changed(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_| window.on_src_text_changed()
        ));
        imp.src_text.buffer().connect_local("end-user-action", false, glib::clone!(
            #[weak(rename_to = window)]
            self,
            #[upgrade_or]
            None,
            move |_| {
                if Settings::get().live_translation() {
                    window.on_translation();
                }
                None
            }
        ));
        imp.dest_text.buffer().connect_changed(glib::clone!(
            #[weak(rename_to = window)]
            self,
            move |_| window.on_dest_text_changed()
        ));
        imp.dest_text.buffer().set_text("");
        imp.trans_spinner.set_visible(false);
        imp.trans_warning.set_visible(false);
    }

    fn setup_spell_checking(&self) {
        // libspelling's Rust bindings expose a TextBufferAdapter; spelling is
        // optional so a missing provider must not block translation.
        let checker = libspelling::Checker::default();
        let Some(buffer) = self.imp().src_text.buffer().downcast::<sourceview5::Buffer>().ok() else {
            return;
        };
        let adapter = libspelling::TextBufferAdapter::new(&buffer, &checker);
        self.imp().src_text.set_extra_menu(Some(&adapter.menu_model()));
        self.imp().src_text.insert_action_group("spelling", Some(&adapter));
        adapter.set_enabled(true);

        let mut supported = std::collections::HashMap::<String, Vec<String>>::new();
        {
            let provider = checker.provider();
            for language in provider.list_languages().iter::<libspelling::Language>().flatten() {
                let Some(code) = language.code() else { continue };
                let code = code.to_string();
                let base = code.split(['_', '-']).next().unwrap_or("").to_string();
                supported.entry(base).or_default().push(code);
            }
        }
        *self.imp().spell_checker_languages.borrow_mut() = supported;
        *self.imp().spell_checker.borrow_mut() = Some(checker);
        *self.imp().spell_adapter.borrow_mut() = Some(adapter);
    }

    fn src_buffer(&self) -> gtk4::TextBuffer {
        self.imp().src_text.buffer()
    }

    fn dest_buffer(&self) -> gtk4::TextBuffer {
        self.imp().dest_text.buffer()
    }

    fn buffer_text(buffer: &gtk4::TextBuffer) -> String {
        let start = buffer.start_iter();
        let end = buffer.end_iter();
        buffer.text(&start, &end, true).to_string()
    }
}

impl DialectWindow {
    // --- provider loading --------------------------------------------------

    fn reload_provider(&self, kind: &str) {
        match kind {
            "translator" => self.load_translator(),
            "tts" => self.load_tts(),
            _ => {}
        }
    }

    fn load_translator(&self) {
        let imp = self.imp();
        imp.translator_loading.set(true);
        imp.main_stack.set_visible_child_name("loading");

        let name = Settings::get().active_translator();
        let Some(factory) = modules::translators().get(name.as_str()).copied() else {
            imp.translator_loading.set(false);
            return;
        };
        let provider = factory();
        if name == "strata" {
            if let Some(app) = self.application() {
                if let Some(app) = app.downcast_ref::<crate::app::DialectApplication>() {
                    app.start_strata_preload(false);
                }
            }
        }
        let src_langs = provider.recent_src_langs();
        let dest_langs = provider.recent_dest_langs();
        *imp.src_langs.borrow_mut() = src_langs;
        *imp.dest_langs.borrow_mut() = dest_langs;
        imp.translator.replace(Some(provider));

        let window = self.clone();
        glib::spawn_future_local(async move {
            let imp = window.imp();
            let mut provider = match imp.translator.borrow_mut().take() {
                Some(provider) => provider,
                None => return,
            };

            let result = provider.init_trans().await;
            imp.translator.replace(Some(provider));
            if let Err(err) = result {
                log::error!("{err}");
                window.show_translator_error(&err.to_string());
                imp.translator_loading.set(false);
                return;
            }

            window.check_navigation_enabled();
            window.check_mistakes();
            window.check_pronunciation();
            window.on_suggest_cancel();
            imp.edit_btn.set_visible(
                imp.translator
                    .borrow()
                    .as_ref()
                    .map(|p| p.supports_suggestions())
                    .unwrap_or(false),
            );

            let (src_languages, dest_languages, supports_detection) = {
                let p = imp.translator.borrow();
                let p = p.as_ref().unwrap();
                (p.src_languages().to_vec(), p.dest_languages().to_vec(), p.supports_detection())
            };
            imp.src_lang_model.set_langs(&src_languages, false, &|code| {
                imp.translator.borrow().as_ref().map(|p| p.get_lang_name(code)).unwrap_or_default()
            });
            imp.dest_lang_model.set_langs(&dest_languages, false, &|code| {
                imp.translator.borrow().as_ref().map(|p| p.get_lang_name(code)).unwrap_or_default()
            });
            imp.src_recent_lang_model.set_langs(&imp.src_langs.borrow(), supports_detection, &|code| {
                imp.translator.borrow().as_ref().map(|p| p.get_lang_name(code)).unwrap_or_default()
            });
            imp.dest_recent_lang_model.set_langs(&imp.dest_langs.borrow(), false, &|code| {
                imp.translator.borrow().as_ref().map(|p| p.get_lang_name(code)).unwrap_or_default()
            });

            let saved_src = imp.src_langs.borrow().first().cloned();
            let src_lang = saved_src
                .filter(|code| src_languages.contains(code))
                .or_else(|| src_languages.first().cloned())
                .unwrap_or_default();
            let set_auto = Settings::get().src_auto() && supports_detection;
            imp.src_lang_selector.set_selected(if set_auto { "auto" } else { &src_lang });

            let saved_dest = imp.dest_langs.borrow().first().cloned();
            let dest_lang = saved_dest
                .filter(|code| dest_languages.contains(code))
                .or_else(|| dest_languages.get(1).cloned())
                .unwrap_or_default();
            imp.dest_lang_selector.set_selected(&dest_lang);

            let chars_limit = imp.translator.borrow().as_ref().unwrap().chars_limit();
            if chars_limit == -1 {
                imp.char_counter.set_label("");
            } else {
                imp.char_counter.set_label(&format!("{}/{}", window.src_buffer().char_count(), chars_limit));
            }

            let (supports_api_key, api_key, required) = {
                let p = imp.translator.borrow();
                let p = p.as_ref().unwrap();
                (p.supports_api_key(), p.api_key(), p.api_key_required())
            };
            if supports_api_key && !api_key.is_empty() {
                let mut provider = imp.translator.borrow_mut().take().unwrap();
                let valid = provider.validate_api_key(&api_key).await;
                imp.translator.replace(Some(provider));
                match valid {
                    Ok(true) => imp.main_stack.set_visible_child_name("translate"),
                    Ok(false) => window.show_api_key_view(false),
                    Err(err) => {
                        log::error!("{err}");
                        window.show_translator_error(&err.to_string());
                    }
                }
            } else if supports_api_key && required {
                window.show_api_key_view(true);
            } else {
                imp.main_stack.set_visible_child_name("translate");
            }

            imp.translator_loading.set(false);
        });
    }

    fn show_translator_error(&self, detail: &str) {
        let imp = self.imp();
        let title = gettext("Failed loading the translation service");
        let description = gettext("Please report this in the Dialect bug tracker if the issue persists.");
        let description = if detail.is_empty() {
            description
        } else {
            format!("{description}\n\n<small><tt>{detail}</tt></small>")
        };
        imp.error_page.set_title(&title);
        imp.error_page.set_description(Some(&description));
        imp.main_stack.set_visible_child_name("error");
    }

    fn show_api_key_view(&self, required: bool) {
        let imp = self.imp();
        if required {
            imp.key_page.set_title(&gettext("API key is required to use the service"));
            imp.key_page
                .set_description(Some(&gettext("Please set an API key in the preferences.")));
        } else {
            imp.key_page.set_title(&gettext("The provided API key is invalid"));
            let required = imp
                .translator
                .borrow()
                .as_ref()
                .map(|p| p.api_key_required())
                .unwrap_or(false);
            if required {
                imp.key_page
                    .set_description(Some(&gettext("Please set a valid API key in the preferences.")));
            } else {
                imp.key_page.set_description(Some(&gettext(
                    "Please set a valid API key or unset the API key in the preferences.",
                )));
                imp.rmv_key_btn.set_visible(true);
            }
        }
        imp.main_stack.set_visible_child_name("api-key");
    }

    fn load_tts(&self) {
        let imp = self.imp();
        imp.src_speech_btn.loading();
        imp.dest_speech_btn.loading();
        let name = Settings::get().active_tts();
        if name.is_empty() {
            imp.tts.replace(None);
            imp.src_speech_btn.set_visible(false);
            imp.dest_speech_btn.set_visible(false);
            return;
        }
        let Some(factory) = modules::tts().get(name.as_str()).copied() else {
            return;
        };
        imp.src_speech_btn.set_visible(true);
        imp.dest_speech_btn.set_visible(true);
        let provider = factory();
        imp.tts.replace(Some(provider));

        let window = self.clone();
        glib::spawn_future_local(async move {
            let imp = window.imp();
            let mut provider = match imp.tts.borrow_mut().take() {
                Some(provider) => provider,
                None => return,
            };
            let result = provider.init_tts().await;
            imp.tts.replace(Some(provider));
            match result {
                Ok(()) => {
                    imp.speech_provider_failed.set(false);
                    imp.src_speech_btn.ready();
                    imp.dest_speech_btn.ready();
                    window.check_speech_enabled();
                }
                Err(err) => {
                    log::error!("{err}");
                    let request_error = matches!(err, ProviderError::Request(_));
                    let button_text = gettext("Failed loading the text-to-speech service. Retry?");
                    let toast_text = if request_error {
                        gettext("Failed loading the text-to-speech service, check for network issues")
                    } else {
                        gettext("Failed loading the text-to-speech service")
                    };
                    imp.speech_provider_failed.set(true);
                    imp.src_speech_btn.error(&button_text);
                    imp.dest_speech_btn.error(&button_text);
                    window.send_notification(&toast_text, None, false, 5);
                    window.check_speech_enabled();
                }
            }
        });
    }

    // --- notifications -----------------------------------------------------

    fn send_notification(
        &self,
        text: &str,
        action: Option<NotificationAction>,
        queue: bool,
        timeout: u32,
    ) {
        let imp = self.imp();
        if !queue {
            // Take first: dismiss() emits a signal whose handler clears this
            // same slot, so the RefMut must be gone before the call.
            let old = imp.toast.borrow_mut().take();
            if let Some(old) = old {
                old.dismiss();
            }
        }
        let toast = libadwaita::Toast::builder().title(text).timeout(timeout).build();
        if let Some(action) = action {
            toast.set_button_label(Some(&action.label));
            toast.set_action_name(Some(&action.name));
        }
        let window = self.clone();
        toast.connect_dismissed(move |_| {
            *window.imp().toast.borrow_mut() = None;
        });
        imp.toast_overlay.add_toast(toast.clone());
        *imp.toast.borrow_mut() = Some(toast);
    }

    fn update_notification(&self, text: &str) {
        if let Some(toast) = self.imp().toast.borrow().as_ref() {
            toast.set_title(text);
        }
    }

    fn dismiss_notification(&self) {
        let toast = self.imp().toast.borrow_mut().take();
        if let Some(toast) = toast {
            toast.dismiss();
        }
    }

    // --- translation -------------------------------------------------------

    pub fn translate(&self, text: &str, src_lang: Option<&str>, dest_lang: Option<&str>) {
        let imp = self.imp();
        let (supports_detection, recent_src, dest_languages) = {
            let p = imp.translator.borrow();
            let Some(p) = p.as_ref() else { return };
            (p.supports_detection(), p.recent_src_langs(), p.dest_languages().to_vec())
        };
        if let Some(src) = src_lang {
            imp.src_lang_selector.set_selected(src);
        } else if supports_detection {
            imp.src_lang_selector.set_selected("auto");
        } else if let Some(src) = recent_src.first() {
            imp.src_lang_selector.set_selected(src);
        }
        if let Some(dest) = dest_lang.filter(|dest| dest_languages.contains(&dest.to_string())) {
            imp.dest_lang_selector.set_selected(dest);
        }
        imp.src_text.buffer().set_text(text);
        self.on_translation();
    }

    pub fn queue_selection_translation(&self, src: Option<String>, dest: Option<String>) {
        if self.is_active() {
            self.translate_selection(src, dest);
        } else {
            self.set_selection_translation_queued(true);
            *self.imp().selection_translation_langs.borrow_mut() = (src, dest);
        }
    }

    pub fn translate_selection(&self, src: Option<String>, dest: Option<String>) {
        let window = self.clone();
        glib::spawn_future_local(async move {
            let Some(display) = gdk4::Display::default() else { return };
            match display.primary_clipboard().read_text_future().await {
                Ok(Some(text)) if !text.is_empty() => window.translate(&text, src.as_deref(), dest.as_deref()),
                Ok(_) => {}
                Err(err) => {
                    log::error!("{err}");
                    window.send_notification(&gettext("Unable to read the selected text."), None, false, 5);
                }
            }
        });
    }

    fn on_translation(&self) {
        let imp = self.imp();
        // The provider is temporarily taken out of its slot while an async
        // request is in flight. Do not drop a new keystroke in that state —
        // queue it below, exactly like Python does with `next_translation`.
        if !imp.translation_loading.get() && imp.translator.borrow().is_none() {
            return;
        }
        if self.appeared_before() {
            return;
        }
        // Take the pending request in a separate statement: an `if let`
        // scrutinee keeps its temporary borrow alive until the end of the
        // whole `if`, which would collide with the borrow below.
        let pending = imp.next_translation.borrow_mut().take();
        let request = if let Some(request) = pending {
            request
        } else {
            let text = Self::buffer_text(&self.src_buffer());
            let request = TranslationRequest::new(
                text,
                imp.src_lang_selector.selected(),
                imp.dest_lang_selector.selected(),
            );
            if imp.translation_loading.get() {
                *imp.next_translation.borrow_mut() = Some(request);
                return;
            }
            request
        };

        imp.trans_spinner.set_visible(true);
        imp.dest_box.set_sensitive(false);
        imp.langs_button_box.set_sensitive(false);

        if request.src == request.dest || request.text.is_empty() {
            imp.trans_warning.set_visible(false);
            self.src_buffer().set_text("");
            self.dest_buffer().set_text("");
            if !imp.translation_loading.get() {
                self.translation_finish();
            }
            return;
        }

        imp.translation_loading.set(true);
        let window = self.clone();
        glib::spawn_future_local(async move {
            let imp = window.imp();
            let mut provider = match imp.translator.borrow_mut().take() {
                Some(provider) => provider,
                None => {
                    imp.translation_loading.set(false);
                    return;
                }
            };
            let result = provider.translate(request.clone()).await;
            imp.translator.replace(Some(provider));

            match result {
                Ok(translation) => {
                    let detected = translation.detected.clone();
                    if let Some(detected) = detected.filter(|_| imp.src_lang_selector.selected() == "auto") {
                        let normalized = {
                            let p = imp.translator.borrow();
                            p.as_ref().map(|p| p.normalize_lang_code(&detected)).unwrap_or(detected)
                        };
                        if Settings::get().src_auto() {
                            imp.src_lang_selector.set_insight(&normalized);
                        } else {
                            imp.src_lang_selector.set_selected(&normalized);
                        }
                    }
                    window.dest_buffer().set_text(&translation.text);
                    window.add_history_entry(translation);
                    window.check_mistakes();
                    window.check_pronunciation();
                    imp.trans_warning.set_visible(false);
                }
                Err(err) => {
                    log::error!("{err}");
                    imp.trans_warning.set_visible(true);
                    window.set_action_enabled("copy", false);
                    window.set_action_enabled("listen-src", false);
                    window.set_action_enabled("listen-dest", false);
                    let (text, action) = match err {
                        ProviderError::Request(_) => (
                            gettext("Translation failed, check for network issues"),
                            Some(NotificationAction {
                                label: gettext("Retry"),
                                name: "win.translation".to_string(),
                            }),
                        ),
                        ProviderError::ApiKeyInvalid(_) => (
                            gettext("The provided API key is invalid"),
                            Some(NotificationAction {
                                label: gettext("Retry"),
                                name: "win.translation".to_string(),
                            }),
                        ),
                        ProviderError::ApiKeyRequired(_) => (
                            gettext("API key is required to use the service"),
                            Some(NotificationAction {
                                label: gettext("Preferences"),
                                name: "app.preferences".to_string(),
                            }),
                        ),
                        _ => (
                            gettext("Translation failed"),
                            Some(NotificationAction {
                                label: gettext("Retry"),
                                name: "win.translation".to_string(),
                            }),
                        ),
                    };
                    window.send_notification(&text, action, false, 5);
                }
            }

            imp.translation_loading.set(false);
            if imp.next_translation.borrow().is_some() {
                window.on_translation();
            } else {
                window.translation_finish();
            }
        });
    }

    fn appeared_before(&self) -> bool {
        let imp = self.imp();
        let p = imp.translator.borrow();
        let Some(p) = p.as_ref() else { return false };
        let src_language = imp.src_lang_selector.selected();
        let dest_language = imp.dest_lang_selector.selected();
        let src_text = Self::buffer_text(&self.src_buffer());
        let Some(translation) = p.history().get(imp.current_history.get()) else {
            return false;
        };
        p.history().len() >= imp.current_history.get() + 1
            && (translation.original.src == src_language || translation.original.src == "auto")
            && translation.original.dest == dest_language
            && translation.original.text == src_text
    }

    fn translation_finish(&self) {
        let imp = self.imp();
        imp.trans_spinner.set_visible(false);
        imp.dest_box.set_sensitive(true);
        imp.langs_button_box.set_sensitive(true);
    }

    // --- history and UI state ---------------------------------------------

    fn current_translation(&self) -> Option<Translation> {
        let imp = self.imp();
        imp.translator
            .borrow()
            .as_ref()?
            .history()
            .get(imp.current_history.get())
            .cloned()
    }

    fn add_history_entry(&self, translation: Translation) {
        let imp = self.imp();
        let mut provider_ref = imp.translator.borrow_mut();
        let Some(provider) = provider_ref.as_mut() else { return };
        let history = provider.history_mut();
        if imp.current_history.get() > 0 {
            history.drain(..imp.current_history.get());
            imp.current_history.set(0);
        }
        if history.len() == TRANS_NUMBER {
            history.pop();
        }
        history.insert(0, translation);
        // The provider borrow must end before signalling the UI, otherwise
        // check_navigation_enabled() borrows it again and panics.
        drop(provider_ref);
        self.check_navigation_enabled();
    }

    fn check_navigation_enabled(&self) {
        let imp = self.imp();
        let len = imp.translator.borrow().as_ref().map(|p| p.history().len()).unwrap_or(0);
        self.set_action_enabled("back", imp.current_history.get() < len.saturating_sub(1));
        self.set_action_enabled("forward", imp.current_history.get() > 0);
    }

    fn check_mistakes(&self) {
        let imp = self.imp();
        let translation = self.current_translation();
        let show = imp
            .translator
            .borrow()
            .as_ref()
            .map(|p| p.supports_mistakes())
            .unwrap_or(false)
            && translation
                .as_ref()
                .and_then(|t| t.mistakes.as_ref())
                .is_some();
        if show {
            let markup = &translation.unwrap().mistakes.unwrap().markup;
            imp.mistakes_label
                .set_markup(&format!("{}<a href=\"#\">{}</a>", gettext("Did you mean: "), markup));
            imp.mistakes.set_reveal_child(true);
        } else {
            imp.mistakes.set_reveal_child(false);
        }
    }

    fn check_pronunciation(&self) {
        let imp = self.imp();
        let supports = imp
            .translator
            .borrow()
            .as_ref()
            .map(|p| p.supports_pronunciation())
            .unwrap_or(false);
        let app = self.application();
        if let Some(action) = app.as_ref().and_then(|app| app.lookup_action("pronunciation")) {
            if let Ok(action) = action.downcast::<gio::SimpleAction>() {
                action.set_enabled(supports);
            }
        }
        if !supports {
            imp.src_pron_revealer.set_reveal_child(false);
            imp.dest_pron_revealer.set_reveal_child(false);
            return;
        }
        let reveal = Settings::get().show_pronunciation();
        let translation = self.current_translation();
        let source = translation.as_ref().filter(|t| t.mistakes.is_none()).and_then(|t| t.pronunciation.src.as_ref());
        if let Some(source) = source {
            imp.src_pron_label.set_label(source);
            imp.src_pron_revealer.set_reveal_child(reveal);
        } else {
            imp.src_pron_revealer.set_reveal_child(false);
        }
        if let Some(dest) = translation.as_ref().and_then(|t| t.pronunciation.dest.as_ref()) {
            imp.dest_pron_label.set_label(dest);
            imp.dest_pron_revealer.set_reveal_child(reveal);
        } else {
            imp.dest_pron_revealer.set_reveal_child(false);
        }
    }

    fn check_speech_enabled(&self) {
        let imp = self.imp();
        let Some(tts) = imp.tts.borrow().as_ref().map(|p| p.tts_languages()) else { return };
        let current = imp.current_speech.borrow();
        let playing_src = current.as_ref().map(|s| s.called_from == "src").unwrap_or(false);
        let playing_dest = current.as_ref().map(|s| s.called_from == "dest").unwrap_or(false);
        let failed = imp.speech_provider_failed.get();
        let loading = imp.speech_loading.get();
        let src_selected = imp.src_lang_selector.selected();
        let dest_selected = imp.dest_lang_selector.selected();
        self.set_action_enabled(
            "listen-src",
            failed
                || (tts.contains(&src_selected)
                    && self.src_buffer().char_count() != 0
                    && !loading
                    && !playing_dest),
        );
        self.set_action_enabled(
            "listen-dest",
            failed
                || (tts.contains(&dest_selected)
                    && self.dest_buffer().char_count() != 0
                    && !loading
                    && !playing_src),
        );
    }

    fn check_switch_enabled(&self) {
        let imp = self.imp();
        let p = imp.translator.borrow();
        let Some(p) = p.as_ref() else { return };
        let src = imp.src_lang_selector.selected();
        let dest = imp.dest_lang_selector.selected();
        self.set_action_enabled(
            "switch",
            p.dest_languages().contains(&src) && p.src_languages().contains(&dest),
        );
    }

    pub fn set_font_size(&self, size: i32) {
        self.imp().src_text.set_font_size(size);
    }

    fn save_settings(&self) {
        if !self.is_maximized() {
            let size = self.default_size();
            Settings::get().set_window_size(size.0, size.1);
        }
        if let Some(provider) = self.imp().translator.borrow().as_ref() {
            provider.set_recent_src_langs(&self.imp().src_langs.borrow());
            provider.set_recent_dest_langs(&self.imp().dest_langs.borrow());
        }
    }
}

impl DialectWindow {
    // --- user actions ------------------------------------------------------

    fn on_back_action(&self) {
        if self.imp().current_history.get() != TRANS_NUMBER {
            self.imp().current_history.set(self.imp().current_history.get() + 1);
            self.history_update();
        }
    }

    fn on_forward_action(&self) {
        if self.imp().current_history.get() != 0 {
            self.imp().current_history.set(self.imp().current_history.get() - 1);
            self.history_update();
        }
    }

    fn history_update(&self) {
        let Some(translation) = self.current_translation() else { return };
        let imp = self.imp();
        imp.src_lang_selector.set_selected(&translation.original.src);
        imp.dest_lang_selector.set_selected(&translation.original.dest);
        self.src_buffer().set_text(&translation.original.text);
        self.dest_buffer().set_text(&translation.text);
        self.check_navigation_enabled();
        self.check_mistakes();
        self.check_pronunciation();
    }

    fn on_switch_action(&self) {
        let imp = self.imp();
        let src_language = imp.src_lang_selector.selected();
        let dest_language = imp.dest_lang_selector.selected();
        if src_language == "auto" {
            return;
        }
        let src_text = Self::buffer_text(&self.src_buffer());
        let dest_text = Self::buffer_text(&self.dest_buffer());
        imp.langs_button_box.set_sensitive(false);
        self.set_action_enabled("translation", false);
        imp.src_lang_selector.set_selected(&dest_language);
        imp.dest_lang_selector.set_selected(&src_language);
        self.src_buffer().set_text(&dest_text);
        self.dest_buffer().set_text(&src_text);
        self.add_history_entry(Translation {
            text: src_text,
            original: TranslationRequest::new(dest_text, src_language, dest_language),
            detected: None,
            mistakes: None,
            pronunciation: Default::default(),
        });
        imp.langs_button_box.set_sensitive(true);
        self.set_action_enabled("translation", self.src_buffer().char_count() != 0);
    }

    fn on_copy_action(&self) {
        let text = Self::buffer_text(&self.dest_buffer());
        if let Some(display) = gdk4::Display::default() {
            display.clipboard().set_text(&text);
            self.send_notification(&gettext("Copied to clipboard"), None, false, 1);
        }
    }

    fn on_paste_action(&self) {
        let window = self.clone();
        glib::spawn_future_local(async move {
            let Some(display) = gdk4::Display::default() else { return };
            if let Ok(Some(text)) = display.clipboard().read_text_future().await {
                let buffer = window.src_buffer();
                let mut end = buffer.end_iter();
                buffer.insert(&mut end, &text);
                buffer.emit_by_name::<()>("end-user-action", &[]);
            }
        });
    }

    fn on_suggest_action(&self) {
        let imp = self.imp();
        imp.dest_toolbar_stack.set_visible_child_name("edit");
        *imp.before_suggest.borrow_mut() = Some(Self::buffer_text(&self.dest_buffer()));
        imp.dest_text.set_editable(true);
    }

    fn on_suggest_cancel(&self) {
        let imp = self.imp();
        imp.dest_toolbar_stack.set_visible_child_name("default");
        if let Some(text) = imp.before_suggest.borrow_mut().take() {
            self.dest_buffer().set_text(&text);
        }
        imp.dest_text.set_editable(false);
    }

    fn on_suggest_ok_action(&self) {
        let window = self.clone();
        glib::spawn_future_local(async move {
            let imp = window.imp();
            let Some(translation) = window.current_translation() else { return };
            let mut provider = match imp.translator.borrow_mut().take() {
                Some(provider) => provider,
                None => return,
            };
            let text = Self::buffer_text(&window.dest_buffer());
            let result = provider
                .suggest(
                    &translation.original.text,
                    &translation.original.src,
                    &translation.original.dest,
                    &text,
                )
                .await;
            imp.translator.replace(Some(provider));
            match result {
                Ok(true) => window.send_notification(&gettext("New translation has been suggested!"), None, false, 5),
                Ok(false) | Err(_) => window.send_notification(&gettext("Suggestion failed."), None, false, 5),
            }
            window.on_suggest_cancel();
        });
    }

    fn on_src_text_changed(&self) {
        let imp = self.imp();
        let Some(provider) = imp.translator.borrow().as_ref().map(|p| p.chars_limit()) else { return };
        let char_count = self.src_buffer().char_count();
        if provider == -1 {
            imp.char_counter.set_label("");
        } else {
            imp.char_counter.set_label(&format!("{char_count}/{provider}"));
            if i64::from(char_count) >= provider {
                self.send_notification(
                    &gettext("{} characters limit reached!").replace("{}", &provider.to_string()),
                    None,
                    false,
                    5,
                );
                let mut end = self.src_buffer().end_iter();
                let mut start = self.src_buffer().iter_at_offset(provider as i32);
                self.src_buffer().delete(&mut start, &mut end);
            }
        }
        let sensitive = char_count != 0;
        self.set_action_enabled("translation", sensitive);
        self.set_action_enabled("clear", sensitive);
        self.check_speech_enabled();
    }

    fn on_dest_text_changed(&self) {
        let imp = self.imp();
        let supports_suggestions = imp
            .translator
            .borrow()
            .as_ref()
            .map(|p| p.supports_suggestions())
            .unwrap_or(false);
        let sensitive = self.dest_buffer().char_count() != 0;
        self.set_action_enabled("copy", sensitive);
        self.set_action_enabled("suggest", sensitive && supports_suggestions);
        self.check_speech_enabled();
    }

    fn on_src_lang_changed(&self) {
        let imp = self.imp();
        let Some(provider) = imp.translator.borrow().as_ref().map(|p| (p.cmp_langs(
            &imp.src_lang_selector.selected(),
            &imp.dest_lang_selector.selected(),
        ), p.supports_detection())) else { return };
        let code = imp.src_lang_selector.selected();
        let dest_code = imp.dest_lang_selector.selected();
        if provider.0 {
            let mut valid = first_exclude(&imp.src_langs.borrow(), &dest_code);
            if let Some(ref candidate) = valid {
                valid = find_item_match(&[candidate.clone()], {
                    let p = imp.translator.borrow();
                    &p.as_ref().unwrap().dest_languages().to_vec()
                });
            }
            if valid.is_none() {
                let p = imp.translator.borrow();
                valid = first_exclude(p.as_ref().unwrap().dest_languages(), &dest_code);
            }
            imp.dest_lang_selector.set_selected(valid.as_deref().unwrap_or(""));
        }

        let src_languages = {
            let p = imp.translator.borrow();
            p.as_ref().unwrap().src_languages().to_vec()
        };
        if src_languages.contains(&code) {
            remember_lang(&mut imp.src_langs.borrow_mut(), &code, 4);
        }
        self.pick_spell_checking_language(&code);
        imp.src_recent_lang_model.set_langs(&imp.src_langs.borrow(), provider.1, &|lang| {
            let p = imp.translator.borrow();
            p.as_ref().map(|p| p.get_lang_name(lang)).unwrap_or_default()
        });
        self.check_switch_enabled();
        self.check_speech_enabled();
    }

    fn on_dest_lang_changed(&self) {
        let imp = self.imp();
        let code = imp.dest_lang_selector.selected();
        let src_code = imp.src_lang_selector.selected();
        let same = imp
            .translator
            .borrow()
            .as_ref()
            .map(|p| p.cmp_langs(&code, &src_code))
            .unwrap_or(false);
        if same {
            let mut valid = first_exclude(&imp.dest_langs.borrow(), &src_code);
            if let Some(ref candidate) = valid {
                valid = find_item_match(&[candidate.clone()], {
                    let p = imp.translator.borrow();
                    &p.as_ref().unwrap().src_languages().to_vec()
                });
            }
            if valid.is_none() {
                let p = imp.translator.borrow();
                valid = first_exclude(p.as_ref().unwrap().src_languages(), &src_code);
            }
            imp.src_lang_selector.set_selected(valid.as_deref().unwrap_or(""));
        }
        remember_lang(&mut imp.dest_langs.borrow_mut(), &code, 4);
        imp.dest_recent_lang_model.set_langs(&imp.dest_langs.borrow(), false, &|lang| {
            let p = imp.translator.borrow();
            p.as_ref().map(|p| p.get_lang_name(lang)).unwrap_or_default()
        });
        self.check_switch_enabled();
        self.check_speech_enabled();
    }

    fn pick_spell_checking_language(&self, lang_code: &str) {
        let base = lang_code.split('-').next().unwrap_or(lang_code).to_string();
        let imp = self.imp();
        let supported = imp.spell_checker_languages.borrow();
        let Some(codes) = supported.get(&base) else { return };
        let selected = if codes.iter().any(|code| code == lang_code) {
            lang_code.to_string()
        } else {
            let underscored = lang_code.replace('-', "_");
            if codes.iter().any(|code| code == &underscored) {
                underscored
            } else {
                codes.first().cloned().unwrap_or_else(|| lang_code.to_string())
            }
        };
        drop(supported);
        let Some(checker) = self.imp().spell_checker.borrow().as_ref().cloned() else {
            return;
        };
        checker.set_language(&selected);
    }

    fn on_mistakes_clicked(&self) -> glib::Propagation {
        self.imp().mistakes.set_reveal_child(false);
        if let Some(translation) = self.current_translation() {
            if let Some(mistakes) = translation.mistakes {
                self.src_buffer().set_text(&mistakes.text);
                self.imp().src_lang_selector.set_selected(&translation.original.src);
                self.imp().dest_lang_selector.set_selected(&translation.original.dest);
            }
        }
        self.on_translation();
        glib::Propagation::Stop
    }
}

impl DialectWindow {
    // --- document translation ---------------------------------------------

    fn on_translate_file_action(&self) {
        if self.imp().document_translation_loading.get() {
            return;
        }
        if self.imp().translator.borrow().is_none() {
            self.send_notification(&gettext("Translation provider is not ready."), None, false, 5);
            return;
        }
        let filter = gtk4::FileFilter::new();
        filter.set_name(Some(&gettext("Documents and text files")));
        for extension in dialect_documents::supported_extensions() {
            filter.add_pattern(&format!("*{extension}"));
            filter.add_pattern(&format!("*{}", extension.to_uppercase()));
        }
        let all = gtk4::FileFilter::new();
        all.set_name(Some(&gettext("All files")));
        all.add_pattern("*");
        let filters = gio::ListStore::new::<gtk4::FileFilter>();
        filters.append(&filter);
        filters.append(&all);

        let dialog = gtk4::FileDialog::builder()
            .title(gettext("Translate File"))
            .modal(true)
            .filters(&filters)
            .default_filter(&all)
            .build();
        dialog.set_filters(Some(&filters));
        dialog.set_default_filter(Some(&all));

        let window = self.clone();
        dialog.open(Some(self), gio::Cancellable::NONE, move |result| {
            match result {
                Ok(file) => {
                    if let Some(path) = file.path() {
                        window.translate_document(path);
                    } else {
                        window.send_notification(
                            &gettext("The selected file is not available as a local file."),
                            None,
                            false,
                            5,
                        );
                    }
                }
                Err(err) => {
                    if !err.matches(gio::IOErrorEnum::Cancelled) {
                        log::error!("{err}");
                    }
                }
            }
        });
    }

    fn translate_document(&self, path: std::path::PathBuf) {
        let imp = self.imp();
        let (provider_name, chars_limit) = {
            let p = imp.translator.borrow();
            let Some(p) = p.as_ref() else { return };
            (p.name().to_string(), p.chars_limit())
        };
        let src = imp.src_lang_selector.selected();
        let dest = imp.dest_lang_selector.selected();
        if src.is_empty() || dest.is_empty() {
            self.send_notification(
                &gettext("Choose source and destination languages first."),
                None,
                false,
                5,
            );
            return;
        }
        if src == dest {
            self.send_notification(
                &gettext("Source and destination languages must be different."),
                None,
                false,
                5,
            );
            return;
        }
        let mut document = match load_document(&path) {
            Ok(document) => document,
            Err(err) => {
                log::error!("Could not open document {}: {}", path.display(), err);
                self.send_notification(
                    &gettext("Could not open file: {} ").replace("{}", &err.to_string()).trim(),
                    None,
                    false,
                    5,
                );
                return;
            }
        };
        if document.segments.is_empty() {
            self.send_notification(
                &gettext("No translatable text was found in this file."),
                None,
                false,
                5,
            );
            return;
        }

        imp.document_translation_loading.set(true);
        self.set_action_enabled("translate-file", false);
        imp.translator_box.set_sensitive(false);
        let format_name = document.format_name.clone();
        let total = document.segments.len();
        self.send_notification(
            &gettext("Translating {format} file… 0/{total}")
                .replace("{format}", &format_name)
                .replace("{total}", &total.to_string()),
            None,
            true,
            0,
        );

        let window = self.clone();
        glib::spawn_future_local(async move {
            let imp = window.imp();
            let max_chars = document_flow::max_chars_for(chars_limit, &provider_name);
            let batches = if provider_name == "strata" {
                document_flow::batch_segments(&document.segments, max_chars)
            } else {
                (0..document.segments.len()).map(|index| vec![index]).collect()
            };

            let result: Result<(), ProviderError> = async {
                let mut provider = imp.translator.borrow_mut().take().ok_or_else(|| {
                    ProviderError::new("Translation provider is not ready")
                })?;
                let mut completed = 0usize;
                for batch in &batches {
                    let values = if provider_name == "strata" {
                        document_flow::translate_strata_batch(
                            &mut provider,
                            &document.segments,
                            batch,
                            &src,
                            &dest,
                            max_chars,
                        )
                        .await?
                    } else {
                        let mut values = Vec::with_capacity(batch.len());
                        for &index in batch {
                            values.push(
                                document_flow::translate_document_text(
                                    &mut provider,
                                    &document.segments[index].text,
                                    &src,
                                    &dest,
                                    max_chars,
                                )
                                .await?,
                            );
                        }
                        values
                    };
                    for (&index, value) in batch.iter().zip(values) {
                        document.apply(index, &value);
                    }
                    completed += batch.len();
                    window.update_notification(
                        &gettext("Translating {format} file… {done}/{total}")
                            .replace("{format}", &format_name)
                            .replace("{done}", &completed.to_string())
                            .replace("{total}", &total.to_string()),
                    );
                }
                imp.translator.replace(Some(provider));
                Ok(())
            }
            .await;

            imp.document_translation_loading.set(false);
            window.set_action_enabled("translate-file", true);
            imp.translator_box.set_sensitive(true);

            match result {
                Ok(()) => {
                    window.dismiss_notification();
                    *imp.document.borrow_mut() = Some(document);
                    window.present_document_save_dialog();
                }
                Err(err) => {
                    log::error!("Document translation failed: {err}");
                    window.send_notification(
                        &gettext("File translation failed: {} ").replace("{}", &err.to_string()).trim(),
                        None,
                        false,
                        8,
                    );
                }
            }
        });
    }

    fn present_document_save_dialog(&self) {
        let document_ref = self.imp().document.borrow();
        let Some(document) = document_ref.as_ref() else { return };
        let name = translated_filename(&document.source, &self.imp().dest_lang_selector.selected());
        let folder = gio::File::for_path(document.source.parent().unwrap_or(std::path::Path::new(".")));
        let dialog = gtk4::FileDialog::builder()
            .title(gettext("Save Translated File"))
            .initial_name(name)
            .initial_folder(&folder)
            .modal(true)
            .build();
        let window = self.clone();
        dialog.save(Some(self), gio::Cancellable::NONE, move |result| {
            match result {
                Ok(file) => {
                    let Some(path) = file.path() else {
                        window.send_notification(
                            &gettext("The selected destination is not a local file."),
                            None,
                            false,
                            5,
                        );
                        return;
                    };
                    let result = window
                        .imp()
                        .document
                        .borrow()
                        .as_ref()
                        .map(|document| document.save(&path));
                    match result {
                        Some(Ok(())) => window.send_notification(
                            &gettext("Translated file saved as {} ")
                                .replace("{}", &path.file_name().unwrap_or_default().to_string_lossy())
                                .trim(),
                            None,
                            false,
                            6,
                        ),
                        Some(Err(err)) => window.send_notification(
                            &gettext("Could not save translated file: {} ")
                                .replace("{}", &err.to_string())
                                .trim(),
                            None,
                            false,
                            8,
                        ),
                        None => {}
                    }
                }
                Err(err) => {
                    if !err.matches(gio::IOErrorEnum::Cancelled) {
                        log::error!("{err}");
                    }
                }
            }
        });
    }

    // --- text-to-speech ----------------------------------------------------

    fn on_src_listen_action(&self) {
        if self.imp().current_speech.borrow().is_some() {
            self.speech_reset(true);
            return;
        }
        let text = Self::buffer_text(&self.src_buffer());
        let lang = self.imp().src_lang_selector.selected();
        self.on_speech(text, lang, "src");
    }

    fn on_dest_listen_action(&self) {
        if self.imp().current_speech.borrow().is_some() {
            self.speech_reset(true);
            return;
        }
        let text = Self::buffer_text(&self.dest_buffer());
        let lang = self.imp().dest_lang_selector.selected();
        self.on_speech(text, lang, "dest");
    }

    fn on_speech(&self, text: String, lang: String, called_from: &'static str) {
        if self.imp().speech_provider_failed.get() {
            self.load_tts();
            return;
        }
        if text.is_empty() || self.imp().tts.borrow().is_none() || self.imp().player.borrow().is_none() {
            return;
        }
        let imp = self.imp();
        imp.speech_loading.set(true);
        *imp.current_speech.borrow_mut() = Some(OngoingSpeech {
            text: text.clone(),
            lang: lang.clone(),
            called_from,
        });
        if called_from == "src" {
            imp.src_speech_btn.loading();
        } else {
            imp.dest_speech_btn.loading();
        }
        self.check_speech_enabled();

        let window = self.clone();
        glib::spawn_future_local(async move {
            let imp = window.imp();
            let mut provider = match imp.tts.borrow_mut().take() {
                Some(provider) => provider,
                None => return,
            };
            let current = imp.current_speech.borrow().clone().unwrap_or(OngoingSpeech {
                text,
                lang,
                called_from,
            });
            let result = provider.speech(&current.text, &current.lang).await;
            imp.tts.replace(Some(provider));
            match result {
                Ok(path) => {
                    let Some(player) = imp.player.borrow().as_ref().cloned() else { return };
                    let uri = format!("file://{}", path.display());
                    player.set_property("uri", uri);
                    let _ = player.set_state(gstreamer::State::Playing);
                    window.add_tick_callback(|window, _| window.gst_progress_timeout());
                }
                Err(err) => {
                    log::error!("{err}");
                    let request_error = matches!(err, ProviderError::Request(_));
                    let text = if request_error {
                        gettext("Text-to-Speech failed, check for network issues")
                    } else {
                        gettext("Text-to-Speech failed")
                    };
                    let action = if called_from == "src" {
                        imp.src_speech_btn.error(&gettext("Text-to-Speech failed. Retry?"));
                        Some(NotificationAction {
                            label: gettext("Retry"),
                            name: "win.listen-src".to_string(),
                        })
                    } else {
                        imp.dest_speech_btn.error(&gettext("Text-to-Speech failed. Retry?"));
                        Some(NotificationAction {
                            label: gettext("Retry"),
                            name: "win.listen-dest".to_string(),
                        })
                    };
                    window.send_notification(&text, action, false, 5);
                    window.speech_reset(false);
                }
            }
        });
    }

    fn speech_reset(&self, set_ready: bool) {
        let imp = self.imp();
        let Some(player) = imp.player.borrow().as_ref().cloned() else { return };
        let _ = player.set_state(gstreamer::State::Null);
        *imp.current_speech.borrow_mut() = None;
        imp.speech_loading.set(false);
        self.check_speech_enabled();
        if set_ready {
            imp.src_speech_btn.ready();
            imp.dest_speech_btn.ready();
        }
    }

    fn gst_progress_timeout(&self) -> glib::ControlFlow {
        let imp = self.imp();
        let Some(player) = imp.player.borrow().as_ref().cloned() else {
            return glib::ControlFlow::Break;
        };
        let playing = imp.current_speech.borrow().is_some()
            && player.current_state() != gstreamer::State::Null;
        if !playing {
            return glib::ControlFlow::Break;
        }
        if let (Some(position), Some(duration)) = (
            player.query_position::<gstreamer::ClockTime>(),
            player.query_duration::<gstreamer::ClockTime>(),
        ) {
            if duration.nseconds() > 0 {
                let fraction = position.nseconds() as f64 / duration.nseconds() as f64;
                if imp.current_speech.borrow().as_ref().map(|s| s.called_from) == Some("src") {
                    imp.src_speech_btn.progress(fraction);
                } else {
                    imp.dest_speech_btn.progress(fraction);
                }
                if imp.speech_loading.get() {
                    imp.speech_loading.set(false);
                    self.check_speech_enabled();
                }
            }
        }
        glib::ControlFlow::Continue
    }
}

#[gtk4::template_callbacks]
impl imp::DialectWindow {
    fn window_of(widget: &gtk4::Widget) -> Option<DialectWindow> {
        widget
            .ancestor(DialectWindow::static_type())
            .and_then(|object| object.downcast::<DialectWindow>().ok())
    }

    #[template_callback(name = "_on_is_active_changed")]
    fn on_is_active_changed(window: &DialectWindow, _pspec: &glib::ParamSpec) {
        if window.is_active() && window.selection_translation_queued() {
            let (src, dest) = std::mem::take(&mut *window.imp().selection_translation_langs.borrow_mut());
            window.set_selection_translation_queued(false);
            window.translate_selection(src, dest);
        }
    }

    #[template_callback(name = "_on_src_lang_changed")]
    fn on_src_lang_changed(selector: &LangSelector, _pspec: &glib::ParamSpec) {
        if let Some(window) = Self::window_of(selector.upcast_ref()) {
            window.on_src_lang_changed();
        }
    }

    #[template_callback(name = "_on_dest_lang_changed")]
    fn on_dest_lang_changed(selector: &LangSelector, _pspec: &glib::ParamSpec) {
        if let Some(window) = Self::window_of(selector.upcast_ref()) {
            window.on_dest_lang_changed();
        }
    }

    #[template_callback(name = "_on_translation")]
    fn on_translation_callback(source: &gtk4::Widget) {
        if let Some(window) = Self::window_of(source) {
            window.on_translation();
        }
    }

    #[template_callback(name = "_on_src_activated")]
    fn on_src_activated(view: &TextView) {
        if !Settings::get().live_translation() {
            if let Some(window) = Self::window_of(view.upcast_ref()) {
                window.on_translation();
            }
        }
    }

    #[template_callback(name = "_on_mistakes_clicked")]
    fn on_mistakes_clicked(label: &gtk4::Label, _uri: &str) -> glib::Propagation {
        if let Some(window) = Self::window_of(label.upcast_ref()) {
            return window.on_mistakes_clicked();
        }
        glib::Propagation::Proceed
    }

    #[template_callback(name = "_on_key_event")]
    fn on_key_event(
        controller: &gtk4::EventControllerKey,
        keyval: gdk4::Key,
        _keycode: u32,
        state: gdk4::ModifierType,
    ) -> glib::Propagation {
        let Some(window) = Self::window_of(controller.widget().as_ref().unwrap()) else {
            return glib::Propagation::Proceed;
        };
        let imp = window.imp();
        let modifiers = state & gtk4::accelerator_get_default_mod_mask();
        if let Some(ch) = keyval.to_unicode() {
            if !ch.is_control()
                && !ch.is_whitespace()
                && (modifiers.is_empty() || modifiers == gdk4::ModifierType::SHIFT_MASK)
                && !imp.dest_text.is_editable()
                && !imp.src_text.has_focus()
            {
                imp.src_text.grab_focus();
                let buffer = imp.src_text.buffer();
                let mut end = buffer.end_iter();
                buffer.insert(&mut end, &ch.to_string());
                return glib::Propagation::Stop;
            }
        }
        glib::Propagation::Proceed
    }

    #[template_callback(name = "_on_retry_load_translator_clicked")]
    fn on_retry_load_translator_clicked(button: &gtk4::Button) {
        if let Some(window) = Self::window_of(button.upcast_ref()) {
            window.reload_provider("translator");
        }
    }

    #[template_callback(name = "_on_remove_key_and_reload_clicked")]
    fn on_remove_key_and_reload_clicked(button: &gtk4::Button) {
        if let Some(window) = Self::window_of(button.upcast_ref()) {
            if let Some(provider) = window.imp().translator.borrow().as_ref() {
                provider.reset_api_key();
            }
            window.reload_provider("translator");
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use dialect_providers::modules::google::GoogleProvider;

    fn test_window() -> Option<DialectWindow> {
        let _ = gstreamer::init();
        let app = gtk4::Application::new(Some("app.drey.Dialect.Tests"), gio::ApplicationFlags::default());
        Some(DialectWindow::new(&app))
    }

    #[test]
    fn translation_is_queued_while_provider_is_in_flight() {
        crate::test_support::with_gtk(|| {
            let Some(window) = test_window() else { return };
            let imp = window.imp();
            // Simulate an in-flight request: the provider slot is empty and the
            // loading flag is set. A second keystroke must land in next_translation.
            imp.translator.replace(None);
            imp.translation_loading.set(true);
            imp.src_text.buffer().set_text("Привіт як справи?");

            window.on_translation();

            let queued = imp.next_translation.borrow().as_ref().map(|request| request.text.clone());
            assert_eq!(queued.as_deref(), Some("Привіт як справи?"));
        });
    }

    #[test]
    fn tts_player_and_bus_watch_are_wired() {
        crate::test_support::with_gtk(|| {
            let Some(window) = test_window() else { return };
            assert!(window.imp().player.borrow().is_some());
            assert!(window.imp().bus_watch.borrow().is_some());
        });
    }

    #[test]
    fn adding_history_does_not_double_borrow_provider() {
        crate::test_support::with_gtk(|| {
            let Some(window) = test_window() else { return };
            window.imp().translator.replace(Some(AnyProvider::Google(GoogleProvider::new())));
            let translation = Translation {
                text: "Hello".to_string(),
                original: TranslationRequest::new("Привіт", "uk", "en"),
                detected: None,
                mistakes: None,
                pronunciation: Default::default(),
            };

            window.add_history_entry(translation);

            let history_len = window
                .imp()
                .translator
                .borrow()
                .as_ref()
                .map(|provider| provider.history().len())
                .unwrap_or(0);
            assert_eq!(history_len, 1);
        });
    }
    #[test]
    fn speech_button_states_update_tooltips() {
        crate::test_support::with_gtk(|| {
            let Some(window) = test_window() else { return };
            let button = window.imp().src_speech_btn.clone();
            button.ready();
            assert_eq!(button.tooltip_text().as_deref(), Some("Listen"));
            button.loading();
            assert_eq!(button.tooltip_text().as_deref(), Some("Loading…"));
            button.error("failed");
            assert_eq!(button.tooltip_text().as_deref(), Some("failed"));
            button.progress(0.5);
            assert_eq!(button.tooltip_text().as_deref(), Some("Cancel Audio"));
        });
    }

}
