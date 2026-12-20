// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Locale and gettext setup matching `dialect/dialect.in` and the search
//! provider launcher. Without binding the gettext domains, `glib::dgettext`
//! calls from the Rust UI would always return the untranslated msgid.

use std::ffi::CString;
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::Once;

extern "C" {
    fn bindtextdomain(domainname: *const c_char, dirname: *const c_char) -> *mut c_char;
    fn bind_textdomain_codeset(domainname: *const c_char, codeset: *const c_char) -> *mut c_char;
    fn textdomain(domainname: *const c_char) -> *mut c_char;
}

static INIT: Once = Once::new();

fn resolve_localedir() -> PathBuf {
    if let Ok(runtime) = std::env::var("DIALECT_LOCALEDIR") {
        if !runtime.is_empty() {
            return PathBuf::from(runtime);
        }
    }
    let configured = env!("DIALECT_LOCALEDIR");
    if !configured.is_empty() {
        return PathBuf::from(configured);
    }

    // Plain `cargo run` has no Meson prefix; try the installed layout next to
    // the binary, then the usual system prefixes.
    if let Ok(exe) = std::env::current_exe() {
        if let Some(prefix) = exe.parent().and_then(|bindir| bindir.parent()) {
            let candidate = prefix.join("share/locale");
            if candidate.exists() {
                return candidate;
            }
        }
    }
    for candidate in ["/usr/local/share/locale", "/usr/share/locale"] {
        let path = PathBuf::from(candidate);
        if path.exists() {
            return path;
        }
    }
    PathBuf::from("/usr/local/share/locale")
}

/// Initialise the C locale and bind the two gettext domains once per process.
pub fn init() {
    INIT.call_once(|| {
        let localedir = resolve_localedir();
        let Ok(dir) = CString::new(localedir.to_string_lossy().as_bytes()) else {
            return;
        };
        let empty = CString::new("").unwrap_or_default();
        let utf8 = CString::new("UTF-8").unwrap_or_default();

        unsafe {
            libc::setlocale(libc::LC_ALL, empty.as_ptr());
            for domain in ["dialect", "dialect-cldr-langs"] {
                let Ok(domain) = CString::new(domain) else { continue };
                bindtextdomain(domain.as_ptr(), dir.as_ptr());
                bind_textdomain_codeset(domain.as_ptr(), utf8.as_ptr());
            }
            if let Ok(domain) = CString::new("dialect") {
                textdomain(domain.as_ptr());
            }
        }
    });
}
