// Copyright 2021 Mufeed Ali
// Copyright 2021 Rafael Mardojai CM
// SPDX-License-Identifier: GPL-3.0-or-later

//! Port of `dialect/session.py` and the provider error types from
//! `dialect/providers/errors.py`.
//!
//! The Python app drives everything from the GLib main loop through
//! `GLibEventLoopPolicy`; `gio` futures here complete on the same main
//! context, so callers use `glib::spawn_future_local` and never need a
//! separate async runtime.

pub mod error;
pub mod session;
pub mod temp;

pub use error::{ProviderError, RequestError};
pub use session::{Http, Session};
pub use temp::temp_audio_file;
