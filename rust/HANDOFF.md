# Dialect Rust port — handoff

Branch `rust-port`, latest commit: `Port GTK shell and application layer to Rust`.

## What landed in this session

- `dialect-shell` is now a real GTK4/libadwaita application:
  - `build.rs` compiles the existing Blueprint files and `preferences.ui`, bundles CSS/icons/appdata as a GResource, and compiles the GSettings schema. Shared UI sources stay with the Python app.
  - `src/main.rs` registers the compiled resource and starts the app.
  - `src/app.rs`: command-line options, actions/accelerators, GStreamer init, Strata background preload, about dialog, preferences action.
  - `src/window.rs`: provider loading, translation/history, language selectors, document translation (including Strata batching), TTS/GStreamer, notifications, file dialogs, template callbacks.
  - `src/preferences.rs`: preferences dialog and provider settings subpage.
  - `src/widgets/`: language selector/row, source text view, speech button, theme switcher.
  - `src/settings.rs`, `src/models.rs`, `src/utils.rs`, `src/defines.rs`, `src/document_flow.rs` port the supporting Python modules; document batching and URL normalization are pure and unit-tested.
- Provider/documents crates gained small APIs needed by the shell (`history_mut`, `reset_*`, `normalize_lang_code`, `ProviderSettings::defaults`, `TextSegment::new`, Strata preload).

## Verification

- `cargo test --workspace`: all tests pass (including 12 new shell unit tests and the existing gTTS/document differential tests).
- `cargo build -p dialect-shell`: clean build.
- `cargo clippy --workspace --all-targets`: no errors; remaining warnings are style/deprecation only.
- `./target/debug/dialect --help` prints the expected CLI options.
- `xvfb-run -a ./target/debug/dialect --text hello --src en --dest uk` runs without crashes or GTK template errors (killed by timeout, as expected for a GUI app).

## Known gaps / next steps

1. Visual QA is not done: under headless Xvfb the window reports `is_visible=true` but no surface appeared in `xwininfo`, so the screenshot showed the wrong desktop window. Run on a real display and check `window.py`-equivalent layout before calling the UI pixel-faithful.
2. `dialect/shortcuts.py` / `shortcuts.blp` are compiled as resources but not wired as a shortcuts window action.
3. Spell checking is set up from libspelling, but the selected spelling language is created fresh in `pick_spell_checking_language` instead of retaining the checker; keep one checker on the window.
4. GStreamer bus watch from Python (`_on_gst_message`) is not connected; playback reset currently relies on the tick callback only.
5. Provider settings page validates settings on a freshly constructed provider rather than the window's live provider object; GSettings/keyring state is shared, but history is not (history lives in the window as in Python).
6. `ProviderPreferences` API-usage level bar (`api_usage_group`, `_load_api_usage`) is in the template but still unpopulated.
7. Deprecation warnings in `widgets/text_view.rs` come from `style_context()`; GTK 4.10 CSS provider API is available and should replace them.

## Useful commands

```bash
cd rust
cargo test --workspace
cargo clippy --workspace --all-targets
cargo build -p dialect-shell
xvfb-run -a ./target/debug/dialect --text hello --src en --dest uk
```
