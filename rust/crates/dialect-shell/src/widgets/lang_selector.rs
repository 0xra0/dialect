// Copyright 2020 Mufeed Ali
// Copyright 2020 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/widgets/lang_selector.py`.

use std::cell::RefCell;
use std::sync::OnceLock;

use gio::prelude::*;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{CompositeTemplate, TemplateChild};

use super::lang_row::LangRow;
use crate::models::{gettext, LanguageList, LangObject};

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/app/drey/Dialect/widgets/lang_selector.ui")]
    pub struct LangSelector {
        #[template_child]
        pub button: TemplateChild<gtk4::MenuButton>,
        #[template_child]
        pub label: TemplateChild<gtk4::Label>,
        #[template_child]
        pub insight: TemplateChild<gtk4::Label>,
        #[template_child]
        pub popover: TemplateChild<gtk4::Popover>,
        #[template_child]
        pub search: TemplateChild<gtk4::SearchEntry>,
        #[template_child]
        pub scroll: TemplateChild<gtk4::ScrolledWindow>,
        #[template_child]
        pub revealer: TemplateChild<gtk4::Revealer>,
        #[template_child]
        pub recent_list: TemplateChild<gtk4::ListBox>,
        #[template_child]
        pub separator: TemplateChild<gtk4::Separator>,
        #[template_child]
        pub lang_list: TemplateChild<gtk4::ListBox>,

        pub selected: RefCell<String>,
        pub model: RefCell<Option<LanguageList>>,
        pub recent_model: RefCell<Option<LanguageList>>,
        pub filter: gtk4::CustomFilter,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LangSelector {
        const NAME: &'static str = "LangSelector";
        type Type = super::LangSelector;
        type ParentType = libadwaita::Bin;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.bind_template_callbacks();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for LangSelector {
        fn properties() -> &'static [glib::ParamSpec] {
            static PROPERTIES: OnceLock<Vec<glib::ParamSpec>> = OnceLock::new();
            PROPERTIES.get_or_init(|| vec![glib::ParamSpecString::builder("selected").build()])
        }

        fn set_property(&self, _id: usize, value: &glib::Value, pspec: &glib::ParamSpec) {
            if pspec.name() == "selected" {
                if let Ok(code) = value.get::<String>() {
                    self.selected.replace(code);
                    self.obj().notify("selected");
                }
            }
        }

        fn property(&self, _id: usize, _pspec: &glib::ParamSpec) -> glib::Value {
            self.selected.borrow().clone().to_value()
        }

        fn signals() -> &'static [glib::subclass::Signal] {
            static SIGNALS: OnceLock<Vec<glib::subclass::Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| {
                vec![glib::subclass::Signal::builder("user-selection-changed").build()]
            })
        }

        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            self.selected.replace(String::new());

            self.search.set_key_capture_widget(Some(&*self.popover));
            let key_events = gtk4::EventControllerKey::new();
            key_events.connect_key_pressed(glib::clone!(
                #[weak]
                obj,
                #[upgrade_or]
                glib::Propagation::Proceed,
                move |_, keyval, _, _| obj.on_search_key_pressed(keyval)
            ));
            self.search.add_controller(key_events);
        }
    }

    impl WidgetImpl for LangSelector {}
    impl libadwaita::subclass::prelude::BinImpl for LangSelector {}

    #[gtk4::template_callbacks]
    impl LangSelector {
        fn ancestor(widget: &gtk4::Widget) -> Option<super::LangSelector> {
            widget
                .ancestor(super::LangSelector::static_type())
                .and_then(|object| object.downcast::<super::LangSelector>().ok())
        }

        #[template_callback(name = "_on_selected_changed")]
        fn on_selected_changed(obj: &super::LangSelector, _pspec: &glib::ParamSpec) {
            let imp = obj.imp();
            let selected = obj.selected();
            if let Some(model) = imp.model.borrow().as_ref() {
                model.set_selected(&selected);
            }
            if selected == "auto" {
                imp.label.set_label(&gettext("Auto"));
            } else {
                imp.label.set_label(&obj.lang_name(&selected));
            }
            imp.insight.set_label("");
        }

        #[template_callback(name = "_activated")]
        fn activated(list: &gtk4::ListBox, row: &gtk4::ListBoxRow) {
            let Some(obj) = Self::ancestor(list.upcast_ref()) else { return };
            obj.imp().popover.popdown();
            if let Ok(row) = row.clone().downcast::<LangRow>() {
                if let Some(lang) = row.lang() {
                    obj.set_selected(&lang.code());
                    obj.emit_by_name::<()>("user-selection-changed", &[]);
                }
            }
        }

        #[template_callback(name = "_popover_show")]
        fn popover_show(popover: &gtk4::Popover) {
            let Some(obj) = Self::ancestor(popover.upcast_ref()) else { return };
            obj.imp().search.grab_focus();
        }

        #[template_callback(name = "_popover_closed")]
        fn popover_closed(popover: &gtk4::Popover) {
            let Some(obj) = Self::ancestor(popover.upcast_ref()) else { return };
            obj.imp().scroll.vadjustment().set_value(0.0);
            obj.imp().search.set_text("");
        }

        #[template_callback(name = "_on_search")]
        fn on_search(entry: &gtk4::SearchEntry) {
            let Some(obj) = Self::ancestor(entry.upcast_ref()) else { return };
            let imp = obj.imp();
            imp.revealer.set_reveal_child(entry.text().is_empty());
            imp.filter.changed(gtk4::FilterChange::Different);
        }

        #[template_callback(name = "_on_search_activate")]
        fn on_search_activate(entry: &gtk4::SearchEntry) -> glib::Propagation {
            let Some(obj) = Self::ancestor(entry.upcast_ref()) else {
                return glib::Propagation::Proceed;
            };
            if !entry.text().is_empty() {
                if let Some(row) = obj.imp().lang_list.row_at_index(0) {
                    obj.imp()
                        .lang_list
                        .emit_by_name::<()>("row-activated", &[&row]);
                }
            }
            glib::Propagation::Proceed
        }
    }

}

glib::wrapper! {
    pub struct LangSelector(ObjectSubclass<imp::LangSelector>)
        @extends gtk4::Widget, libadwaita::Bin,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Actionable, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Accessible;
}

impl LangSelector {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    pub fn selected(&self) -> String {
        self.imp().selected.borrow().clone()
    }

    pub fn set_selected(&self, code: &str) {
        if self.selected() != code {
            self.set_property("selected", code);
        } else {
            // Python still runs the notify callback on assignment when the
            // value is unchanged, e.g. after reload_translator.
            self.notify("selected");
        }
    }

    pub fn connect_user_selection_changed<F: Fn(&Self) + 'static>(
        &self,
        callback: F,
    ) -> glib::SignalHandlerId {
        self.connect_local("user-selection-changed", false, move |values| {
            let obj = values[0].get::<Self>().expect("signal sender");
            callback(&obj);
            None
        })
    }

    pub fn button(&self) -> gtk4::MenuButton {
        self.imp().button.get()
    }

    pub fn popup(&self) {
        self.imp().button.popup();
    }

    /// Set the detected-language hint shown next to "Auto".
    pub fn set_insight(&self, code: &str) {
        if self.selected() == "auto" {
            self.imp()
                .insight
                .set_label(&format!("({})", self.lang_name(code)));
        }
    }

    fn lang_name(&self, code: &str) -> String {
        self.imp()
            .model
            .borrow()
            .as_ref()
            .map(|model| {
                model
                    .store()
                    .iter::<LangObject>()
                    .flatten()
                    .find(|lang| lang.code() == code)
                    .map(|lang| lang.name())
                    .unwrap_or_default()
            })
            .unwrap_or_default()
            .pipe(|name| if name.is_empty() { code.to_string() } else { name })
    }

    fn on_search_key_pressed(&self, keyval: gdk4::Key) -> glib::Propagation {
        if keyval == gdk4::Key::Escape {
            self.imp().popover.popdown();
        } else if keyval == gdk4::Key::Down {
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }

    /// Python `bind_models`: sorted + filtered main list, unchanged recent list.
    pub fn bind_models(&self, langs: &LanguageList, recent: &LanguageList) {
        let imp = self.imp();
        *imp.model.borrow_mut() = Some(langs.clone());
        *imp.recent_model.borrow_mut() = Some(recent.clone());

        imp.filter.set_filter_func(glib::clone!(
            #[weak(rename_to = selector)]
            self,
            #[upgrade_or]
            false,
            move |item| {
                let Some(lang) = item.downcast_ref::<LangObject>() else {
                    return false;
                };
                let search = selector.imp().search.text();
                if search.is_empty() {
                    return true;
                }
                match fancy_regex::Regex::new(&format!("(?i){search}")) {
                    Ok(regex) => regex.is_match(&lang.name()).unwrap_or(false),
                    Err(_) => false,
                }
            }
        ));

        let sorter = gtk4::CustomSorter::new(|a, b| {
            let (Some(a), Some(b)) = (a.downcast_ref::<LangObject>(), b.downcast_ref::<LangObject>()) else {
                return gtk4::Ordering::Equal;
            };
            a.name().to_lowercase().cmp(&b.name().to_lowercase()).into()
        });
        let sorted = gtk4::SortListModel::new(Some(langs.model().clone()), Some(sorter));
        let filtered = gtk4::FilterListModel::new(Some(sorted), Some(imp.filter.clone()));

        imp.lang_list.bind_model(Some(&filtered), |item| {
            let lang = item.downcast_ref::<LangObject>().expect("language row item");
            LangRow::new(lang).upcast()
        });
        imp.recent_list.bind_model(Some(recent.model()), |item| {
            let lang = item.downcast_ref::<LangObject>().expect("recent language row item");
            LangRow::new(lang).upcast()
        });

        recent.model().connect_items_changed(glib::clone!(
            #[weak(rename_to = selector)]
            self,
            move |_, _, _, _| {
                if let Some(model) = selector.imp().recent_model.borrow().as_ref() {
                    model.set_selected(&selector.selected());
                }
            }
        ));
    }
}

/// Tiny helper to allow `.pipe(...)` without importing extra traits.
trait Pipe: Sized {
    fn pipe<T>(self, f: impl FnOnce(Self) -> T) -> T {
        f(self)
    }
}
impl Pipe for String {}

impl Default for LangSelector {
    fn default() -> Self {
        Self::new()
    }
}
