<img height="128" src="data/app.drey.Dialect.svg" align="left"/>

# Dialect + Strata (Rust)

A Rust-only fork of [Dialect](https://github.com/dialect-app/dialect), the GNOME
translation app. It is local-only: translations go through **Strata** or any
OpenAI-compatible `/v1` server such as Ollama, llama.cpp server, LM Studio or
vLLM. There are no bundled cloud translation providers.

![Dialect](preview.png?raw=true)

## Features

- **Local OpenAI-compatible translation** — configurable instance URL, optional
  Bearer API key and model; works with Strata and any standard OpenAI
  `/v1/models` + `/v1/chat/completions` server
- **Rust + GTK4/libadwaita** implementation (no Python runtime)
- English ↔ Ukrainian translation with automatic EN/UK detection
- Remembers the selected source and destination languages across restarts
- Translation history, clipboard buttons and spell checking
- Document translation with structure preservation for text, JSON, CSV, TSV,
  key-value, HTML, XML, SRT, DOCX, ODT and EPUB
- Background Strata/OpenAI backend preload at startup
- Explicit translation via Ctrl+Enter / Enter shortcut or the Translate button
  (no live translation)
- No cloud providers, no TTS, no GNOME Shell search-provider integration

## Building

The GTK UI definitions (`shortcuts.blp`, `window.blp`, widget Blueprints,
`preferences.ui`, CSS and icons) live in `ui/` and are compiled into the binary
by `build.rs`. Packaging is Meson-only.

### Requirements

- Rust toolchain and Cargo
- GTK4 (>= 4.17.5) `gtk4`
- GtkSourceView 5 `gtksourceview-5`
- libadwaita (>= 1.7.0) `libadwaita`
- libsoup (>= 3.0) `libsoup`
- libsecret `libsecret-1`
- libspelling `libspelling-1`
- blueprint-compiler
- Meson `meson` (>= 0.60), Ninja `ninja`
- gettext tools (`msgfmt`, `xgettext`, `msgmerge`)

### Building from Git

```bash
git clone https://github.com/0xra0/dialect.git
cd dialect
meson setup builddir --prefix=/usr --buildtype=release
ninja -C builddir
sudo meson install -C builddir
# or on a desktop with polkit:
pkexec meson install -C builddir
```

The Meson build installs `/usr/bin/dialect`, desktop/metainfo/icon files, the
GSettings schema, D-Bus service and translations. Use
`-Dprofile=development` for the `.Devel` application id and version suffix.

For development:

```bash
cd rust
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p dialect-shell
```

## Configuring a local OpenAI-compatible server

1. Start any OpenAI-compatible server and load a translation-capable model, for
   example [Strata](https://github.com/Niko1221/Strata), Ollama, llama.cpp
   server, LM Studio or vLLM. The provider uses `/v1/models` and
   `/v1/chat/completions`.
2. Open **Preferences → Translation Provider** and select **Strata (Local AI)**
   (the single bundled local provider).
3. Configure:
   - **Instance URL** — any HTTP/HTTPS base URL, with or without `/v1`
     (e.g. `localhost:8080`, `http://127.0.0.1:8087`,
     `https://host/api/v1`). `/v1` and `/v1/chat/completions` are appended
     automatically when needed.
   - **API Key** — optional; sent as a `Bearer` token.
   - **Model** — defaults to `qwen4-35b-a3b`; set it to any model name accepted
     by your server.

The provider sends a standard `chat/completions` request (`model`, `messages`,
`temperature`, `stream: false`) and accepts either string or array
`message.content` responses. Automatic language detection distinguishes
English and Ukrainian only.

## Verification

- `cargo test --workspace` — 40 tests pass
- `cargo clippy --workspace --all-targets` — clean
- Real Strata testing covers UI translation, document translation with save
  dialog, English ↔ Ukrainian direction switching and instance/model validation
- Meson build/install and desktop/schema/appstream validation pass
- Tested on Hyprland (GTK4/X11 and native file dialog)

## Contributing

Pull requests are welcome. This repository is Rust-only; keep clippy clean and
run `cargo test --workspace` before submitting.

### Translations

Dialect has already been translated into many languages (see the
[translations repository](https://github.com/dialect-app/po/blob/main/README.md)).
Please help translate Dialect through
[Weblate](https://hosted.weblate.org/engage/dialect/).

<a href="https://hosted.weblate.org/engage/dialect/">
<img src="https://hosted.weblate.org/widgets/dialect/-/dialect/multi-auto.svg" alt="Translation status" />
</a>

## About this fork

This fork replaces the Python application with a Rust GTK4/libadwaita
implementation and keeps a single local OpenAI-compatible translation provider.
Cloud providers, TTS, live translation, GNOME Shell search integration and
Flatpak packaging were removed. Based on
[upstream Dialect](https://github.com/dialect-app/dialect) and licensed under the
same [GPL-3.0-or-later license](LICENSE).

## License

[GNU General Public License 3 or later](https://www.gnu.org/licenses/gpl-3.0.en.html)
