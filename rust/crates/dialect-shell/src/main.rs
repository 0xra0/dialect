// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Entry point for the Rust Dialect shell.

use gio::prelude::ApplicationExtManual;

use dialect_shell::app::DialectApplication;
use dialect_shell::settings::ensure_schema_env;

fn main() -> glib::ExitCode {
    dialect_shell::locale::init();
    ensure_schema_env();
    gio::resources_register_include!("dialect.gresource")
        .expect("failed to register compiled GTK resources");
    let app = DialectApplication::new();
    app.run()
}
