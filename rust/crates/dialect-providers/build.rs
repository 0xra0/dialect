// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exposes the profile's application id to the provider settings/schema code.

fn main() {
    let app_id = std::env::var("DIALECT_APP_ID").unwrap_or_else(|_| "app.drey.Dialect".to_string());
    println!("cargo:rustc-env=DIALECT_APP_ID={app_id}");
    println!("cargo:rerun-if-env-changed=DIALECT_APP_ID");
}
