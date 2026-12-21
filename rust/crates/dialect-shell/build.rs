// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Builds the GTK resources and GSettings schema used by the Rust shell.
//!
//! The UI sources live in `ui/` as Blueprint `.blp` files and shared assets.
//! Blueprint is compiled into the staging directory, then bundled with the
//! CSS files and icons through `glib-compile-resources`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const BLUEPRINTS: &[&str] = &[
    "shortcuts.blp",
    "window.blp",
    "widgets/lang_selector.blp",
    "widgets/lang_row.blp",
    "widgets/provider_preferences.blp",
    "widgets/speech_button.blp",
    "widgets/theme_switcher.blp",
];

fn run(cmd: &mut Command, what: &str) {
    let status = cmd
        .status()
        .unwrap_or_else(|err| panic!("failed to run {what}: {err}"));
    assert!(status.success(), "{what} failed with {status}");
}

fn copy(src: &Path, dst: &Path) {
    fs::copy(src, dst)
        .unwrap_or_else(|err| panic!("failed to copy {} -> {}: {err}", src.display(), dst.display()));
}

fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let workspace = manifest.join("../..");
    let repo = workspace.join("../");
    let ui_dir = repo.join("ui");
    let data_dir = repo.join("data");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Meson passes these for the selected profile. Plain Cargo builds keep the
    // release id and workspace version.
    let app_id = env::var("DIALECT_APP_ID").unwrap_or_else(|_| "app.drey.Dialect".to_string());
    let profile = env::var("DIALECT_PROFILE").unwrap_or_default();
    let version = env::var("DIALECT_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());
    let localedir = env::var("DIALECT_LOCALEDIR").unwrap_or_default();
    let stage = out_dir.join("resources");
    let schema_dir = out_dir.join("schemas");

    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(stage.join("widgets")).unwrap();
    fs::create_dir_all(stage.join("icons")).unwrap();
    let _ = fs::remove_dir_all(&schema_dir);
    fs::create_dir_all(&schema_dir).unwrap();

    // Blueprint sources.
    let mut cmd = Command::new("blueprint-compiler");
    cmd.current_dir(&ui_dir);
    cmd.arg("batch-compile");
    cmd.arg(&stage);
    cmd.arg(".");
    for blp in BLUEPRINTS {
        cmd.arg(blp);
    }
    run(&mut cmd, "blueprint-compiler");
    println!("cargo:rerun-if-changed={}", ui_dir.display());

    // GtkShortcutsWindow is not exposed as a gtk4-rs subclass, so load the
    // compiled blueprint as a normal Builder UI instead of duplicating its
    // content in Rust. Remove the template declaration/signal handler and turn
    // the root into an ordinary object with an id.
    let shortcuts_ui = stage.join("shortcuts.ui");
    let shortcuts_source = fs::read_to_string(&shortcuts_ui).unwrap();
    let shortcuts_builder = shortcuts_source
        .replacen(
            "<template class=\"DialectShortcutsWindow\" parent=\"GtkShortcutsWindow\">",
            "<object class=\"GtkShortcutsWindow\" id=\"DialectShortcutsWindow\">",
            1,
        )
        .replacen("    <signal name=\"show\" handler=\"_on_show\"/>\n", "", 1)
        .replace("</template>", "</object>");
    assert!(
        shortcuts_builder.contains("<object class=\"GtkShortcutsWindow\" id=\"DialectShortcutsWindow\">"),
        "failed to convert shortcuts.ui template into a Builder UI"
    );
    fs::write(&shortcuts_ui, shortcuts_builder).unwrap();

    // Static UI sources and styles.
    copy(&ui_dir.join("preferences.ui"), &stage.join("preferences.ui"));
    copy(&ui_dir.join("style.css"), &stage.join("style.css"));
    copy(
        &ui_dir.join("icons/settings-symbolic.svg"),
        &stage.join("icons/settings-symbolic.svg"),
    );
    copy(
        &ui_dir.join("icons/speakers-broken-symbolic.svg"),
        &stage.join("icons/speakers-broken-symbolic.svg"),
    );

    // Metainfo/appdata embedded for AdwAboutDialog.new_from_appdata.
    let metainfo_src = fs::read_to_string(data_dir.join("app.drey.Dialect.metainfo.xml.in.in")).unwrap();
    let metainfo = metainfo_src.replace("@app-id@", &app_id);
    fs::write(stage.join("appdata.xml"), metainfo).unwrap();

    let gresource_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<gresources>
  <gresource prefix="/app/drey/Dialect">
    <file compressed="true">style.css</file>
    <file compressed="true">preferences.ui</file>
    <file compressed="true">shortcuts.ui</file>
    <file compressed="true">window.ui</file>
    <file compressed="true">widgets/lang_row.ui</file>
    <file compressed="true">widgets/lang_selector.ui</file>
    <file compressed="true">widgets/provider_preferences.ui</file>
    <file compressed="true">widgets/speech_button.ui</file>
    <file compressed="true">widgets/theme_switcher.ui</file>
    <file compressed="true">appdata.xml</file>
  </gresource>
  <gresource prefix="/app/drey/Dialect/icons/scalable/emblems/">
    <file alias="dialect-settings-symbolic.svg">icons/settings-symbolic.svg</file>
    <file alias="dialect-speakers-broken-symbolic.svg">icons/speakers-broken-symbolic.svg</file>
  </gresource>
</gresources>
"#;
    let xml_path = out_dir.join("dialect.gresource.xml");
    fs::write(&xml_path, gresource_xml).unwrap();
    let gresource = out_dir.join("dialect.gresource");
    let mut cmd = Command::new("glib-compile-resources");
    cmd.arg("--sourcedir").arg(&stage);
    cmd.arg("--target").arg(&gresource);
    cmd.arg(&xml_path);
    run(&mut cmd, "glib-compile-resources");

    // GSettings schema, configured exactly like data/meson.build does.
    let schema_src = fs::read_to_string(data_dir.join("app.drey.Dialect.gschema.xml.in")).unwrap();
    let schema = schema_src.replace("@app-id@", &app_id);
    let schema_path = schema_dir.join(format!("{app_id}.gschema.xml"));
    fs::write(&schema_path, schema).unwrap();
    let mut cmd = Command::new("glib-compile-schemas");
    cmd.arg("--targetdir").arg(&schema_dir);
    cmd.arg(&schema_dir);
    run(&mut cmd, "glib-compile-schemas");

    println!("cargo:rustc-env=DIALECT_GRESOURCE={}", gresource.display());
    println!("cargo:rustc-env=DIALECT_SCHEMA_DIR={}", schema_dir.display());
    println!("cargo:rustc-env=DIALECT_APP_ID={app_id}");
    println!("cargo:rustc-env=DIALECT_PROFILE={profile}");
    println!("cargo:rustc-env=DIALECT_VERSION={version}");
    println!("cargo:rustc-env=DIALECT_LOCALEDIR={localedir}");
    println!("cargo:rerun-if-env-changed=DIALECT_LOCALEDIR");
    println!("cargo:rerun-if-env-changed=DIALECT_APP_ID");
    println!("cargo:rerun-if-env-changed=DIALECT_PROFILE");
    println!("cargo:rerun-if-env-changed=DIALECT_VERSION");
    println!("cargo:rerun-if-changed={}", ui_dir.join("preferences.ui").display());
    println!("cargo:rerun-if-changed={}", ui_dir.join("style.css").display());
    println!("cargo:rerun-if-changed={}", data_dir.join("app.drey.Dialect.gschema.xml.in").display());
    println!("cargo:rerun-if-changed={}", data_dir.join("app.drey.Dialect.metainfo.xml.in.in").display());
}
