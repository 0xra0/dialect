// Copyright 2023 Mufeed Ali
// Copyright 2023 Rafael Mardojai CM
// Copyright 2023 Libretto
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/widgets/textview.py`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

use gdk4::prelude::*;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;

static NEXT_FONT_CLASS: AtomicUsize = AtomicUsize::new(1);

thread_local! {
    static CSS_PROVIDER: RefCell<Option<gtk4::CssProvider>> = const { RefCell::new(None) };
    static FONT_SIZES: RefCell<HashMap<String, i32>> = RefCell::new(HashMap::new());
}

fn set_font_css(class: &str, size: i32) {
    CSS_PROVIDER.with(|provider_slot| {
        let mut provider_slot = provider_slot.borrow_mut();
        if provider_slot.is_none() {
            let provider = gtk4::CssProvider::new();
            if let Some(display) = gdk4::Display::default() {
                gtk4::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk4::STYLE_PROVIDER_PRIORITY_USER,
                );
            }
            *provider_slot = Some(provider);
        }
        let provider = provider_slot.as_ref().expect("CSS provider initialized");
        FONT_SIZES.with(|sizes| {
            let mut sizes = sizes.borrow_mut();
            sizes.insert(class.to_string(), size);
            let mut css = String::new();
            for (class, size) in sizes.iter() {
                css.push_str(&format!(".{class} {{ font-size: {size}pt; }}\n"));
            }
            provider.load_from_string(&css);
        });
    });
}

mod imp {
    use super::*;

    #[derive(glib::Properties)]
    #[properties(wrapper_type = super::TextView)]
    pub struct TextView {
        /// Whether Ctrl must be held for Enter to trigger a translation.
        #[property(get, set)]
        activate_mod: Cell<bool>,
        #[property(get, set)]
        font_size: Cell<i32>,
        pub font_class: RefCell<String>,
    }

    impl Default for TextView {
        fn default() -> Self {
            Self {
                activate_mod: Cell::new(true),
                font_size: Cell::new(11),
                font_class: RefCell::new(String::new()),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for TextView {
        const NAME: &'static str = "TextView";
        type Type = super::TextView;
        type ParentType = sourceview5::View;

        fn class_init(_klass: &mut Self::Class) {}
    }

    #[glib::derived_properties]
    impl ObjectImpl for TextView {
        fn signals() -> &'static [glib::subclass::Signal] {
            static SIGNALS: OnceLock<Vec<glib::subclass::Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| vec![glib::subclass::Signal::builder("activate").build()])
        }

        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.connect_notify_local(Some("font-size"), |obj, _| obj.update_font_css());

            obj.set_wrap_mode(gtk4::WrapMode::WordChar);

            let key_ctrlr = gtk4::EventControllerKey::new();
            key_ctrlr.connect_key_pressed(glib::clone!(
                #[weak]
                obj,
                #[upgrade_or]
                glib::Propagation::Proceed,
                move |_controller, keyval, _keycode, state| obj.on_key_pressed(keyval, state)
            ));
            obj.add_controller(key_ctrlr);

            let scroll_ctrlr =
                gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
            scroll_ctrlr.connect_scroll(glib::clone!(
                #[weak]
                obj,
                #[upgrade_or]
                glib::Propagation::Proceed,
                move |controller, _dx, dy| obj.on_scroll(controller, dy)
            ));
            obj.add_controller(scroll_ctrlr);

            let class = format!(
                "dialect-font-{}",
                NEXT_FONT_CLASS.fetch_add(1, Ordering::Relaxed)
            );
            *self.font_class.borrow_mut() = class.clone();
            obj.add_css_class("dialect-sourceview");
            obj.add_css_class(&class);

            let font_size = crate::settings::Settings::get().system_font_size();
            self.font_size.set(font_size);
            obj.update_font_css();
        }
    }

    impl WidgetImpl for TextView {}
    impl gtk4::subclass::prelude::TextViewImpl for TextView {}
    impl sourceview5::subclass::prelude::ViewImpl for TextView {}
}

glib::wrapper! {
    pub struct TextView(ObjectSubclass<imp::TextView>)
        @extends gtk4::Widget, gtk4::TextView, sourceview5::View,
        @implements gio::ActionGroup, gio::ActionMap,
                    gtk4::Buildable, gtk4::ConstraintTarget, gtk4::Accessible, gtk4::Scrollable;
}

impl TextView {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    pub fn connect_activate<F: Fn(&Self) + 'static>(&self, callback: F) -> glib::SignalHandlerId {
        self.connect_local("activate", false, move |values| {
            let obj = values[0].get::<Self>().expect("activate signal sender");
            callback(&obj);
            None
        })
    }

    pub fn emit_activate(&self) {
        self.emit_by_name::<()>("activate", &[]);
    }

    /// Reload the CSS after the generated `font-size` setter changed the value.
    fn update_font_css(&self) {
        let class = self.imp().font_class.borrow().clone();
        if class.is_empty() {
            return;
        }
        set_font_css(&class, self.font_size());
    }

    pub fn font_size_inc(&self) {
        self.set_font_size(self.font_size() + 5);
    }

    pub fn font_size_dec(&self) {
        let new_size = self.font_size() - 5;
        if new_size >= 6 {
            self.set_font_size(new_size);
        }
    }

    fn on_key_pressed(&self, keyval: gdk4::Key, state: gdk4::ModifierType) -> glib::Propagation {
        let modifiers = state & gtk4::accelerator_get_default_mod_mask();
        let control_mask = gdk4::ModifierType::CONTROL_MASK;
        let enter_keys = [gdk4::Key::Return, gdk4::Key::KP_Enter];

        if modifiers == control_mask {
            if enter_keys.contains(&keyval) && self.activate_mod() {
                self.emit_activate();
                return glib::Propagation::Stop;
            }
        } else if enter_keys.contains(&keyval) && !self.activate_mod() {
            self.emit_activate();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    fn on_scroll(&self, controller: &gtk4::EventControllerScroll, dy: f64) -> glib::Propagation {
        if controller.current_event_state() == gdk4::ModifierType::CONTROL_MASK {
            if dy > 0.0 {
                self.font_size_dec();
            } else {
                self.font_size_inc();
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }
}

impl Default for TextView {
    fn default() -> Self {
        Self::new()
    }
}
