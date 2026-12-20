// Copyright 2020 Mufeed Ali
// Copyright 2020 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `LangRow` in `dialect/widgets/lang_selector.py`.

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use gtk4::{CompositeTemplate, TemplateChild};

use crate::models::LangObject;

mod imp {
    use super::*;

    #[derive(Default, CompositeTemplate)]
    #[template(resource = "/app/drey/Dialect/widgets/lang_row.ui")]
    pub struct LangRow {
        #[template_child]
        pub name: TemplateChild<gtk4::Label>,
        #[template_child]
        pub selection: TemplateChild<gtk4::Image>,
        pub lang: std::cell::RefCell<Option<LangObject>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LangRow {
        const NAME: &'static str = "LangRow";
        type Type = super::LangRow;
        type ParentType = gtk4::ListBoxRow;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for LangRow {}
    impl WidgetImpl for LangRow {}
    impl ListBoxRowImpl for LangRow {}
}

glib::wrapper! {
    pub struct LangRow(ObjectSubclass<imp::LangRow>)
        @extends gtk4::Widget, gtk4::ListBoxRow,
        @implements gio::ActionGroup, gio::ActionMap, gtk4::Actionable, gtk4::Buildable,
                    gtk4::ConstraintTarget, gtk4::Accessible;
}

impl LangRow {
    pub fn new(lang: &LangObject) -> Self {
        let row: Self = glib::Object::builder().build();
        row.imp().name.set_label(&lang.name());
        row.set_tooltip_text(Some(&lang.name()));
        row.imp()
            .name
            .set_ellipsize(pango::EllipsizeMode::End);
        lang.bind_property("selected", &*row.imp().selection, "visible")
            .sync_create()
            .build();
        *row.imp().lang.borrow_mut() = Some(lang.clone());
        row
    }

    pub fn lang(&self) -> Option<LangObject> {
        self.imp().lang.borrow().clone()
    }
}
