// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! GNOME Shell search provider service for the Rust shell.

fn main() -> glib::ExitCode {
    dialect_shell::search_provider::run()
}
