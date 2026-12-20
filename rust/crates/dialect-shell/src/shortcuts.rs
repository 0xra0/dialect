// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/shortcuts.py`.
//!
//! `GtkShortcutsWindow` is not subclassable from gtk4-rs, so the Blueprint
//! tree is built with the public Shortcuts* API instead of a composite
//! template. The rows and actions are identical to `shortcuts.blp`.

use gtk4::prelude::*;

use crate::models::{gettext, pgettext};
use crate::settings::Settings;

/// Small builder for a `GtkShortcutsShortcut`.
fn shortcut(title: &str, accelerator: Option<&str>, action: Option<&str>) -> gtk4::ShortcutsShortcut {
    let item = gtk4::ShortcutsShortcut::builder().title(title).build();
    item.set_accelerator(accelerator);
    item.set_action_name(action);
    item
}

/// Port of `DialectShortcutsWindow`.
pub struct ShortcutsWindow {
    widget: gtk4::ShortcutsWindow,
}

impl ShortcutsWindow {
    pub fn new() -> Self {
        let widget = gtk4::ShortcutsWindow::builder().modal(true).build();
        let section = gtk4::ShortcutsSection::builder()
            .section_name("shortcuts")
            .max_height(10)
            .build();

        let translator = gtk4::ShortcutsGroup::builder()
            .title(pgettext("shortcuts window", "Translator"))
            .build();
        let translate = shortcut(
            &pgettext("shortcuts window", "Translate"),
            Some(Settings::get().translate_accel()),
            None,
        );
        translator.add_shortcut(&translate);
        translator.add_shortcut(&shortcut(
            &pgettext("shortcuts window", "Translate File"),
            Some("<Primary>O"),
            None,
        ));
        translator.add_shortcut(&shortcut(
            &pgettext("shortcuts window", "Switch Languages"),
            None,
            Some("win.switch"),
        ));
        translator.add_shortcut(&shortcut(
            &pgettext("shortcuts window", "Select source language"),
            None,
            Some("win.from"),
        ));
        translator.add_shortcut(&shortcut(
            &pgettext("shortcuts window", "Select destination language"),
            None,
            Some("win.to"),
        ));
        translator.add_shortcut(&shortcut(
            &gettext("Clear source text"),
            None,
            Some("win.clear"),
        ));
        translator.add_shortcut(&shortcut(
            &gettext("Copy translation"),
            None,
            Some("win.copy"),
        ));
        translator.add_shortcut(&shortcut(
            &gettext("Show Pronunciation"),
            None,
            Some("app.pronunciation"),
        ));
        translator.add_shortcut(&shortcut(
            &gettext("Increase font size"),
            None,
            Some("win.font-size-inc"),
        ));
        translator.add_shortcut(&shortcut(
            &gettext("Decrease font size"),
            None,
            Some("win.font-size-dec"),
        ));
        section.add_group(&translator);

        let tts = gtk4::ShortcutsGroup::builder()
            .title(pgettext("shortcuts window", "Text-to-Speech"))
            .build();
        tts.add_shortcut(&shortcut(
            &gettext("Listen to source text"),
            None,
            Some("win.listen-src"),
        ));
        tts.add_shortcut(&shortcut(
            &gettext("Listen to translation"),
            None,
            Some("win.listen-dest"),
        ));
        section.add_group(&tts);

        let navigation = gtk4::ShortcutsGroup::builder()
            .title(pgettext("shortcuts window", "Navigation"))
            .build();
        navigation.add_shortcut(&shortcut(
            &gettext("Go back in history"),
            None,
            Some("win.back"),
        ));
        navigation.add_shortcut(&shortcut(
            &gettext("Go forward in history"),
            None,
            Some("win.forward"),
        ));
        section.add_group(&navigation);

        let general = gtk4::ShortcutsGroup::builder()
            .title(pgettext("shortcuts window", "General"))
            .build();
        general.add_shortcut(&shortcut(
            &gettext("Preferences"),
            None,
            Some("app.preferences"),
        ));
        general.add_shortcut(&shortcut(
            &pgettext("shortcut window", "Shortcuts"),
            None,
            Some("win.show-help-overlay"),
        ));
        general.add_shortcut(&shortcut(&gettext("Quit"), None, Some("app.quit")));
        section.add_group(&general);

        widget.add_section(&section);

        // Python updates the row on ::show; keep the same observable behaviour.
        widget.connect_show(move |_| {
            let settings = Settings::get();
            translate.set_visible(!settings.live_translation());
            translate.set_accelerator(Some(settings.translate_accel()));
        });

        Self { widget }
    }

    pub fn show_for(&self, parent: &gtk4::Window) {
        self.widget.set_transient_for(Some(parent));
        self.widget.set_modal(true);
        self.widget.present();
    }
}

impl Default for ShortcutsWindow {
    fn default() -> Self {
        Self::new()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_window_builds() {
        if gtk4::init().is_err() {
            return;
        }
        let window = ShortcutsWindow::new();
        window.widget.set_title(Some("Dialect Shortcuts"));
    }
}
