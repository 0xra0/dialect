// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! GTK widget ports living under `dialect/widgets/`.

pub use lang_row::LangRow;
pub use lang_selector::LangSelector;
pub use speech_button::SpeechButton;
pub use text_view::TextView;
pub use theme_switcher::ThemeSwitcher;

pub mod lang_row;
pub mod lang_selector;
pub mod speech_button;
pub mod text_view;
pub mod theme_switcher;
