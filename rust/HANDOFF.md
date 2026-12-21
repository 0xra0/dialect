# Dialect Rust port — handoff

The repository is now Rust-only. The Python app and Python packaging files were
removed, and the Flatpak manifests/CI job were removed in favor of Meson.
Shared UI assets live in `ui/` (Blueprint files, `preferences.ui`, CSS and
symbolic icons).

## Layout

- `rust/crates/dialect-shell` — GTK4/libadwaita app, `dialect` binary,
  settings, models, locale, document flow, preferences and widgets. `build.rs` compiles `ui/`, embeds GResource/appdata, compiles the
  schema and converts `shortcuts.ui` into a Builder-loadable UI.
- `rust/crates/dialect-providers` — the single local OpenAI-compatible
  provider (`strata` compatibility name) and provider settings/keyring handling.
- `rust/crates/dialect-documents` — text/JSON/CSV/TSV/key-value/HTML/XML/SRT/
  DOCX/ODT/EPUB loading, segment translation application and saving.
- `rust/crates/dialect-session` — libsoup HTTP session/error mapping and secure
  temporary files.
- `ui/` — shared Blueprint/CSS/icon sources; `data/` — desktop, metainfo,
  schema, icons, D-Bus service; `po/` — gettext catalogs.
- Root Meson always builds the Rust workspace plus desktop, schema, D-Bus
  service, translations and icons. `-Dprofile=development` selects `.Devel`
  ids/version.
- Flatpak build files were removed; the only packaging/build integration is
  Meson (plus direct Cargo development builds). CI runs a Meson build/test job.

## Fixes completed

- Translation queue/history RefCell double-borrow crashes fixed; input typed
  while a request is in flight is queued and histories update safely.
- Preferences dialog lifetime fixed: the application keeps a strong reference
  while the `AdwDialog` is presented; wrapper `@extends` hierarchy corrected.
- `ProviderObject` GType registration/filename and `is_not_true` callback fixed;
  preferences dialog and provider subpage build and present.
- Shortcuts window now loads the compiled `ui/shortcuts.blp` via `Gtk.Builder`
  (no manual duplicate shortcut list); build.rs converts the template root.
- Gettext locale setup binds `dialect` and `dialect-cldr-langs`, sets UTF-8 and
  implements the fallback chain for `gettext`/`pgettext`.
- GTK 4.10+ CSS API used for per-view font sizes (display-wide provider plus
  unique classes); deprecated `StyleContext`/`load_from_data` and
  `style-dark.css` removed.
- All clippy warnings fixed (`cargo clippy --workspace --all-targets` is clean).
- Cloud translation providers (Google, DeepL, Kagi, Bing, Yandex,
  LibreTranslate, Lingva), all TTS/speech infrastructure and GStreamer
  dependencies were removed. Only the local OpenAI-compatible provider remains.
- Live translation was removed; translation is always explicit (Ctrl+Enter or
  the Translate button). GNOME Shell search-provider integration and its
  desktop-search switch were removed for the Hyprland-only setup.
- The remaining provider now sends a standard OpenAI payload (`model`,
  `messages`, `temperature`, `stream`) without Strata-specific fields, accepts
  string or array `message.content`, supports `/v1`-suffixed base URLs and
  optional Bearer API keys. A legacy GSettings `api-key` emission panic was
  fixed using a detailed `changed` signal emission.
- Rust test suite runs GTK template tests on one dedicated GTK thread and skips
  cleanly when no display is available.

## Verification performed

- `cargo test --workspace` under Xvfb/`GDK_BACKEND=x11`: 40 tests pass, zero
  failures (plus 2 opt-in ignored real Strata tests) (documents, providers, shell, GTK templates, locale, document flow,
  theme, preferences).
- `cargo clippy --workspace --all-targets`: clean.
- Meson fresh setup/build/install produces `bin/dialect`, desktop/metainfo/icons,
  GSettings schema and the main D-Bus service; `meson test` validates desktop,
  schema and appstream files. Development profile installs `.Devel` files.
- Installed desktop/DBus activation tested under an isolated D-Bus session and
  Xvfb: `org.freedesktop.Application.Activate` starts the window.
- Real Strata server (port 8087) tested:
  - ignored integration tests (`real_strata.rs`): `en→uk` JSON document
    translation (`Привіт`, `Доброго ранку`), `uk→en` sentence
    (`Привіт, як справи?` → `Hello, how are you?`), instance/model validation;
  - actual GTK UI automation: typed/pasted `Hello world`, Ctrl+Enter, copy
    action → clipboard `Привіт, світ`.
- Real document UI flow with portal-gtk file chooser under Xvfb:
  `input.json` translated via real Strata and saved as `input.uk.json` with
  `{"title":"Привіт","note":"Доброго ранку"}`.
- Confirmed on the real Hyprland desktop by the user: real Strata translation
  works, document translation works, and the Hyprland file-selection dialog
  works.
- Generic strict OpenAI-compatible fake server test: verified `/v1` URL,
  Bearer API-key header, exact standard request fields, model selection and
  array-content response parsing.
- Shortcuts window rendered from Blueprint resource (OCR verified Translator,
  General groups).
- Preferences dialog and provider settings subpage rendered (OCR verified
  Providers, Strata (Local AI), Behavior, Instance URL/model rows).
- Theme switcher test updates GSettings and Adwaita style manager
  (auto/light/dark).
- Locale test with compiled Ukrainian catalogs verified `gettext`/`pgettext`.

## Remember selected languages

- Added per-provider `src-lang` / `dest-lang` GSettings keys for the exact
  selected language (including `auto`).
- The window persists selections immediately on language changes and also on
  `close-request` / `unrealize`; it restores the saved pair on startup, falling
  back to `Default to Auto` / recent languages on first run.
- Recent-language lists remain in `src-langs` / `dest-langs` for the dropdown.
- Verified on Xvfb + real Strata: selecting source Ukrainian (dest auto-switched
  to English), quitting, and relaunching restored `uk → en`; translating
  `Привіт` produced `Hi` without touching the selectors.

## Remaining / environment-specific checks

1. API character-usage bar (`api_char_usage`) is implemented but was not
   exercised against a live paid API provider.
2. Provider settings validation uses a fresh provider instance (GSettings and
   keyring are shared; history is not).

## Useful commands

```bash
cd rust
cargo test --workspace
cargo clippy --workspace --all-targets
# Opt-in real backend tests (configure provider in GSettings/keyfile first)
cargo test -p dialect-shell --test real_strata -- --ignored --nocapture
```

Meson install: `meson setup builddir --prefix=/usr/local && ninja -C builddir && meson install -C builddir`.
