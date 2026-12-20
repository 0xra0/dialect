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

- `cargo test --workspace`: all tests pass (19 shell unit tests, including a GTK test that builds both `PreferencesDialog` and `ProviderPreferences` under Xvfb, plus the existing gTTS/document differential tests). The GTK test is skipped when no display is available.
- `cargo build -p dialect-shell`: clean build.
- `cargo clippy --workspace --all-targets`: no errors; remaining warnings are style/deprecation only.
- `./target/debug/dialect --help` prints the expected CLI options.
- `xvfb-run -a ./target/debug/dialect --text hello --src en --dest uk` runs without crashes or GTK template errors (killed by timeout, as expected for a GUI app).
- Real Strata server retest after the borrow fixes: Ukrainian → English translation works, including punctuation and digits (`Текст! приклад! тест 1-2-3-4` → `Text! example! test 1-2-3-4`). No crash on follow-up input.
- User screenshots from a real display confirm the main window renders correctly: two panes, header language selectors/navigation/menu, text entry, clear/copy/speech buttons, language dropdown with search and recent entries, About dialog, file chooser and toast/error feedback. Translation of a short test string failed only because no provider backend was configured.

## Preferences-dialog crash found and fixed

The user screenshots showed `Invalid type 'ProviderObject'` while building `DialectPreferencesDialog`. Fixed by registering `ProviderObject` in `class_init`, renaming its GType to `ProviderObject` to match `preferences.ui`, and correcting the `is_not_true` function-callback signature. Both preferences templates now build in a dedicated GTK test.

## Continued parity work

- Added `shortcuts.rs`: the GTK4 Rust bindings cannot subclass `ShortcutsWindow`, so the `shortcuts.blp` tree is constructed with the public `ShortcutsSection`/`Group`/`Shortcut` API. `win.show-help-overlay` presents it, and the Translate row visibility/accelerator follow `live-translation` and `translate-accel` like `shortcuts.py`.
- The spell checker and its `TextBufferAdapter` are retained on the window; `pick_spell_checking_language` reuses the stored checker.
- GStreamer `playbin` is created during window setup and a local bus watch resets speech state on EOS/error.
- Provider preferences now populate the character-usage level bar and label from `api_char_usage()`.
- Enabled the gtk4 `v4_14` feature for the Shortcuts* APIs.

## Real-server crash fixed

A real Strata test (`Привіт`, then `Привіт як справи?`) produced two `BorrowMutError` panics:
- `on_translation()` re-borrowed `next_translation` while the `if let` temporary was still alive when queueing a request during an in-flight translation. The pending request is now taken in its own statement; the provider slot being temporarily empty during an async call no longer discards keystrokes.
- `add_history_entry()` called `check_navigation_enabled()` while still holding a mutable provider borrow; the borrow is now dropped first.
- The same `if let` borrow pattern in `send_notification()` / `dismiss_notification()` was fixed because `Toast::dismiss()` clears the same slot from a signal handler.

Added two window tests covering the in-flight queue path and history insertion (run with `GDK_BACKEND=x11` under Xvfb).

## Packaging and QA added

- Meson option `-Duse_rust_binary=true` builds and installs the Rust binary via `rust/meson.build`; default builds still install the Python app. Verified with `meson setup`, `ninja rust/dialect` and `DESTDIR` install (binary lands in `bindir` alongside desktop/metainfo/schema files). Cargo release build is used for installs.
- Development profile is parameterized end to end: Meson passes `DIALECT_APP_ID`, `DIALECT_PROFILE` and `DIALECT_VERSION` to Cargo build scripts; `dialect-shell` and `dialect-providers` embed the selected id. Verified `-Dprofile=development -Duse_rust_binary=true` builds and installs `.Devel` desktop/service/schema/metainfo files, and the installed Devel binary starts cleanly under Xvfb. Plain Cargo builds still default to `app.drey.Dialect`.
- `README.md` documents both the Meson option and plain Cargo workflow.
- `document_flow` gained a small `DocumentTranslator` trait; async tests now verify chunked segment translation, Strata marker batching and the one-request-per-segment fallback with a deterministic mock.
- Window test asserts the GStreamer `playbin` and local bus watch are wired.
- GTK template tests now run through a single dedicated GTK thread (`test_support::with_gtk`), avoiding the GTK single-thread initialization race when `cargo test` runs tests in parallel. They skip cleanly if GTK cannot initialize (no display).

## Search provider

- Added `search_provider.rs` and the `dialect-search-provider` binary implementing `org.gnome.Shell.SearchProvider2` (`GetInitialResultSet`, `GetSubsearchResultSet`, `GetResultMetas`, `ActivateResult`, `LaunchSearch`).
- Mirrors the Python service: disabled-search message when live/shell search is off, lazy translator loading, live translation with clipboard result, result metadata, and launching `dialect --text ...` from a sibling binary.
- The D-Bus `a{sv}` metas are explicitly variant-wrapped; `Variant -> Variant` identity conversion otherwise produces `a{ss}`.
- Meson's Rust option now builds/installs both `dialect` and `dialect-search-provider`, plus the `.SearchProvider.ini` and D-Bus `.SearchProvider.service` files (default and `.Devel` ids verified by configure).
- Verified the service with `dbus-run-session` + `gdbus`: `GetInitialResultSet`, `GetSubsearchResultSet`, `GetResultMetas`, and `ActivateResult` for a clipboard id.

## Locale / gettext

- Added `locale.rs`: initializes the C locale, binds `dialect` and `dialect-cldr-langs` gettext domains, sets UTF-8 codeset and the default `dialect` text domain. Called by both the shell binary and `dialect-search-provider`.
- Meson passes `DIALECT_LOCALEDIR`; plain Cargo builds resolve `<prefix>/share/locale` next to the binary or the usual system paths, with a runtime `DIALECT_LOCALEDIR` override.
- `models::gettext`/`pgettext` now implement Python's `dialect` → `dialect-cldr-langs` fallback chain, including `dpgettext2` contexts for language names and shortcuts.
- Verified with Ukrainian catalogs: disabled search-provider result translates to `Перекладіть «hello world» за допомогою Google`, and a guarded locale test checks both `gettext` and `pgettext` fallback (`Скопіювати`, `українська`).

## Full verification pass (no real Strata translation)

- `cargo test --workspace` (under Xvfb with `GDK_BACKEND=x11`): 46 tests pass — 16 documents, 5 providers, 25 shell; no failures.
- Headless run (`env -u DISPLAY cargo test -p dialect-shell --lib`): 25 tests pass; GTK-dependent tests skip cleanly.
- Locale test with compiled Ukrainian catalogs: `gettext` and `pgettext` fallback verified.
- `cargo clippy --workspace --all-targets`: no errors.
- Meson: default Python build compiles; Rust default release build/install produces both binaries, search-provider files and metainfo/schema; Rust Devel configure/build/install produces `.Devel` ids and installed binaries start cleanly under Xvfb.
- Installed CLI `--help` lists all options; both default and Devel Xvfb smoke runs start without crashes.
- D-Bus search provider: disabled search path, `GetSubsearchResultSet`, `GetResultMetas`, clipboard `ActivateResult`, `LaunchSearch` (fake sibling binary captured `--text hello world`), and live translation path against a local fake OpenAI-compatible HTTP server (Strata) all pass.
- Document formats: roundtrip tests for plain, JSON, CSV, TSV, key-value, HTML, XML, SRT, DOCX, ODT and EPUB; `document_flow` end-to-end translation+saving verified for JSON and CSV; Strata batching/fallback verified with a mock.
- TTS: `playbin` and local bus watch wiring asserted; speech button `ready/loading/error/progress` tooltip states tested. Real audio output and network TTS were not exercised.
- Real Strata translation was intentionally skipped per request (requires running the Strata server).

## Known gaps / next steps

1. Provider settings page validates settings on a freshly constructed provider rather than the window's live provider object; GSettings/keyring state is shared, but history is not (history lives in the window as in Python).
2. Deprecation warnings in `widgets/text_view.rs` come from `style_context()`; GTK 4.10 CSS provider API is available and should replace them.
3. `Adw` warns that `style-dark.css` is deprecated; harmless but can be removed from the GResource with a matching CSS cleanup.
4. Run one more real-display pass over Preferences subpages, shortcuts, document translation and TTS playback; screenshots so far covered the main window, language selector, About dialog, file chooser and toasts.

## Useful commands

```bash
cd rust
cargo test --workspace
cargo clippy --workspace --all-targets
cargo build -p dialect-shell
xvfb-run -a ./target/debug/dialect --text hello --src en --dest uk
```
