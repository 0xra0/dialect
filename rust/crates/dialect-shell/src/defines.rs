// Copyright 2020 gi-lom
// Copyright 2020 Mufeed Ali
// Copyright 2020 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/define.in` constants used by the shell.

/// Application id used for GSettings, resources and the D-Bus name.
pub const APP_ID: &str = env!("DIALECT_APP_ID");
/// Development profile marker set by Meson (`"Devel"` or `""`).
pub const PROFILE: &str = env!("DIALECT_PROFILE");
/// Resource prefix compiled by `build.rs`.
pub const RES_PATH: &str = "/app/drey/Dialect";
/// Application version from the workspace package (or Meson profile suffix).
pub const VERSION: &str = env!("DIALECT_VERSION");

/// Number of translations kept in history (`TRANS_NUMBER`).
pub const TRANS_NUMBER: usize = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_python_defaults() {
        assert_eq!(APP_ID, "app.drey.Dialect");
        assert_eq!(RES_PATH, "/app/drey/Dialect");
        assert_eq!(TRANS_NUMBER, 10);
        assert_eq!(VERSION, "2.6.1");
    }
}
