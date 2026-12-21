<img height="128" src="data/app.drey.Dialect.svg" align="left"/>

# Dialect + Strata

A fork of [Dialect](https://github.com/dialect-app/dialect), the GNOME translation app, with local English ↔ Ukrainian translation through [Strata](https://github.com/Niko1221/Strata). The original translation providers remain available.

![Dialect](preview.png?raw=true)

## Translation Provider

This fork is local-only. It ships a single translation provider that talks to
any OpenAI-compatible `/v1` server — including [Strata](https://github.com/Niko1221/Strata),
Ollama, llama.cpp server, LM Studio, vLLM or hosted OpenAI-style endpoints if
you choose to point it at one. There are no bundled cloud translation providers.

## Features

- Local OpenAI-compatible translation with a configurable endpoint, API key and model
- Translation history
- Automatic language detection (EN/UK detection)
- Clipboard buttons
- Local file translation with supported text and document formats
- Background Strata backend check (preloads/validates the backend when the app starts)

## Installation

The package links below install upstream Dialect and **do not include this fork's Strata provider**. Build this fork from source to use Strata.

### Flathub

<a href='https://flathub.org/apps/details/app.drey.Dialect'><img alt='Download on Flathub' src='https://flathub.org/api/badge?svg&locale=en'/></a>

### Arch Linux

The stable version is available from the official `Extra` repository: [`dialect`](https://archlinux.org/packages/extra/any/dialect/) and the latest git revision is available as an AUR package: [`dialect-git`](https://aur.archlinux.org/packages/dialect-git/)

### Fedora

Dialect is available for Fedora 33 and later:

```bash
sudo dnf install dialect
```

### Debian

Dialect is available in Debian 12 and later:

```bash
sudo apt-get install dialect
```

## Building

This repository now contains only the Rust implementation. The GTK UI definitions
(Blueprint files, `preferences.ui`, CSS and icons) live in `ui/` and are compiled
into the binary by `build.rs`.

### Requirements

- Rust toolchain and Cargo
- GTK4 (>= 4.17.5) `gtk4`
- GtkSourceView 5 `gtksourceview-5`
- libadwaita (>= 1.7.0) `libadwaita`
- libsoup (>= 3.0) `libsoup`
- libsecret `libsecret-1`
- libspelling `libspelling-1`
- GStreamer 1.0 `gstreamer`
- blueprint-compiler
- Meson `meson`, Ninja `ninja`
- gettext tools (`msgfmt`, `xgettext`, `msgmerge`)

### Building from Git

```bash
git clone --recurse-submodules https://github.com/0xra0/dialect.git
cd dialect
meson setup builddir --prefix=/usr/local
ninja -C builddir
sudo ninja -C builddir install
```

The Meson build installs the main `dialect` binary, the GNOME Shell search
provider `dialect-search-provider`, the desktop/metainfo/icon files, GSettings
schema, D-Bus services and translations. Use `-Dprofile=development` for the
`.Devel` application id and version suffix.

For development, build and test directly with Cargo:

```bash
cd rust
cargo test --workspace
cargo run -p dialect-shell
```

## Contributing

Pull requests are welcome. For major changes, please open an issue first to discuss what you would like to change.

### Translations

Dialect has already been translated into many languages (see the [translations repository](https://github.com/dialect-app/po/blob/main/README.md) file). Please help translate Dialect into more languages through [Weblate](https://hosted.weblate.org/engage/dialect/).

<a href="https://hosted.weblate.org/engage/dialect/">
<img src="https://hosted.weblate.org/widgets/dialect/-/dialect/multi-auto.svg" alt="Translation status" />
</a>

## Local OpenAI-compatible translation

1. Start any OpenAI-compatible server (for example [Strata](https://github.com/Niko1221/Strata), Ollama, llama.cpp server, LM Studio or vLLM) and load a translation-capable model. The provider uses the standard `/v1/models` and `/v1/chat/completions` endpoints.
2. In Dialect, open **Preferences → Translation Provider** and select **Strata (Local AI)** (the single bundled local provider).
3. Configure the settings:
    - **Instance URL** — any HTTP or HTTPS base URL including the `/v1` suffix if your server has one (e.g. `localhost:8080`, `http://127.0.0.1:8087`, `https://host/api/v1`); `/v1` and `/v1/chat/completions` are appended automatically when needed.
    - **API Key** — optional; sent as a `Bearer` token when set.
    - **Model** — defaults to `qwen4-35b-a3b`; set it to any model name accepted by your server. Model validation only requires a non-empty name so custom and local servers work without a fixed catalog.

The provider sends a standard `chat/completions` request (`model`, `messages`, `temperature`, `stream: false`) and reads either string or array `message.content` responses. Automatic detection distinguishes English and Ukrainian only.

## About this fork

This repository adds Strata integration to [upstream Dialect](https://github.com/dialect-app/dialect). For upstream releases, packages, translations, and general project information, see the upstream project. This fork is licensed under the same [GPL-3.0-or-later license](LICENSE).

## License

[GNU General Public License 3 or later](https://www.gnu.org/licenses/gpl-3.0.en.html)
