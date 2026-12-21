// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/shortcuts.py`.
//!
//! `GtkShortcutsWindow` is not exposed as a gtk4-rs subclass, so `build.rs`
//! converts the compiled `shortcuts.blp` output into a Builder UI and this
//! wrapper loads it from the GResource. The shortcut definitions stay in one
//! place (the Blueprint file) for both the UI and any future edits.

use gtk4::prelude::*;

use crate::settings::Settings;

/// Port of `DialectShortcutsWindow`.
pub struct ShortcutsWindow {
    widget: gtk4::ShortcutsWindow,
}

fn update_translate_shortcut(shortcut: &gtk4::ShortcutsShortcut) {
    let settings = Settings::get();
    shortcut.set_visible(!settings.live_translation());
    shortcut.set_accelerator(Some(settings.translate_accel()));
}

impl ShortcutsWindow {
    pub fn new() -> Self {
        let builder = gtk4::Builder::from_resource("/app/drey/Dialect/shortcuts.ui");
        let widget: gtk4::ShortcutsWindow = builder
            .object("DialectShortcutsWindow")
            .expect("shortcuts.ui root GtkShortcutsWindow");
        let translate: gtk4::ShortcutsShortcut = builder
            .object("translate_shortcut")
            .expect("translate_shortcut in shortcuts.ui");

        update_translate_shortcut(&translate);
        widget.connect_show(move |_| update_translate_shortcut(&translate));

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
    fn shortcuts_window_builds_from_blueprint_resource() {
        crate::test_support::with_gtk(|| {
            let window = ShortcutsWindow::new();
            assert!(window.widget.is_modal());
        });
    }
}
