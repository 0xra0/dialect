// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rust shell for Dialect, ported from `dialect/*.py`.

pub mod app;
pub mod defines;
pub mod document_flow;
pub mod locale;
pub mod models;
pub mod preferences;
pub mod search_provider;
pub mod settings;
pub mod shortcuts;
pub mod widgets;
pub mod window;
pub mod utils;

#[cfg(test)]
pub(crate) mod test_support {
    use std::panic::AssertUnwindSafe;
    use std::sync::mpsc::{channel, Sender};
    use std::sync::OnceLock;

    /// GTK can only be initialized on one thread, while `cargo test` runs each
    /// test on a worker thread. Route every GTK test through one dedicated
    /// thread so all template/widget tests share the same GTK main thread.
    type GtkJob = Box<dyn FnOnce() + Send>;
    static GTK: OnceLock<Option<Sender<GtkJob>>> = OnceLock::new();

    fn sender() -> Option<&'static Sender<Box<dyn FnOnce() + Send>>> {
        GTK.get_or_init(|| {
            let (tx, rx) = channel::<GtkJob>();
            let (ready_tx, ready_rx) = channel::<bool>();
            std::thread::spawn(move || {
                let ready = gtk4::init().is_ok();
                let _ = ready_tx.send(ready);
                if !ready {
                    return;
                }
                while let Ok(job) = rx.recv() {
                    job();
                }
            });
            if ready_rx.recv().unwrap_or(false) {
                Some(tx)
            } else {
                None
            }
        })
        .as_ref()
    }

    pub fn with_gtk<F: FnOnce() + Send + 'static>(f: F) {
        crate::settings::ensure_schema_env();
        let _ = gstreamer::init();
        static RESOURCES: std::sync::Once = std::sync::Once::new();
        RESOURCES.call_once(|| {
            gio::resources_register_include!("dialect.gresource").unwrap();
        });

        let Some(tx) = sender() else { return };
        let (done_tx, done_rx) = channel();
        tx.send(Box::new(move || {
            let result = std::panic::catch_unwind(AssertUnwindSafe(f));
            let _ = done_tx.send(result);
        }))
        .unwrap();
        if let Err(payload) = done_rx.recv().unwrap() {
            std::panic::resume_unwind(payload);
        }
    }
}
