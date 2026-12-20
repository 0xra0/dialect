// Copyright 2024 Mufeed Ali
// Copyright 2024 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/widgets/speech_button.py`.

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{CompositeTemplate, TemplateChild};

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/app/drey/Dialect/widgets/speech_button.ui")]
    pub struct SpeechButton {
        #[template_child]
        pub stack: TemplateChild<gtk4::Stack>,
        #[template_child]
        pub progress_bar: TemplateChild<gtk4::ProgressBar>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SpeechButton {
        const NAME: &'static str = "SpeechButton";
        type Type = super::SpeechButton;
        type ParentType = gtk4::Button;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for SpeechButton {}
    impl WidgetImpl for SpeechButton {}
    impl ButtonImpl for SpeechButton {}
}

glib::wrapper! {
    pub struct SpeechButton(ObjectSubclass<imp::SpeechButton>)
        @extends gtk4::Widget, gtk4::Button,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Actionable, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Accessible;
}

impl SpeechButton {
    pub fn new() -> Self {
        glib::Object::builder().build()
    }

    pub fn ready(&self) {
        self.imp().stack.set_visible_child_name("ready");
        self.set_tooltip_text(Some(&crate::models::gettext("Listen")));
        self.imp().progress_bar.set_visible(false);
    }

    pub fn progress(&self, fraction: f64) {
        let stack = &self.imp().stack;
        if stack.visible_child_name().as_deref() != Some("progress") {
            stack.set_visible_child_name("progress");
            self.set_tooltip_text(Some(&crate::models::gettext("Cancel Audio")));
            self.imp().progress_bar.set_visible(true);
        }
        self.imp().progress_bar.set_fraction(fraction);
    }

    pub fn error(&self, message: &str) {
        self.imp().stack.set_visible_child_name("error");
        self.set_tooltip_text(Some(message));
        self.imp().progress_bar.set_visible(false);
    }

    pub fn loading(&self) {
        self.imp().stack.set_visible_child_name("loading");
        self.set_tooltip_text(Some(&crate::models::gettext("Loading…")));
        self.imp().progress_bar.set_visible(false);
    }
}

impl Default for SpeechButton {
    fn default() -> Self {
        Self::new()
    }
}
