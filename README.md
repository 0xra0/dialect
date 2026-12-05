<img height="128" src="data/app.drey.Dialect.svg" align="left"/>

# Dialect + Strata

A fork of [Dialect](https://github.com/dialect-app/dialect), the GNOME translation app, with local English ↔ Ukrainian translation through [Strata](https://github.com/Niko1221/Strata). The original translation providers remain available.

![Dialect](preview.png?raw=true)

## Translation Providers

- Local AI: **Strata** — English ↔ Ukrainian translation through Strata's OpenAI-compatible API with a configurable endpoint and model.
- Proprietary:
    - [Google Translate](https://translate.google.com/)
    - [DeepL](https://www.deepl.com/en/translator) - Requires a Free or Paid API key.
    - [Kagi Translate](https://translate.kagi.com/) - Requires session token (not complete URL) from [Kagi settings](https://kagi.com/settings/user_details) as API Key.
    - [Microsoft Translator (Bing)](https://www.bing.com/translator)
    - [Yandex Translate](https://translate.yandex.com/)
- Open Source:
    - LibreTranslate - Use any public instance, defaults to [our own](https://lt.dialectapp.org/).
    - Lingva Translate - Use any public instance, defaults to [our own](https://lingva.dialectapp.org/).

## Features

- Translation history
- Automatic language detection
- Text to speech
- Clipboard buttons
- Local file translation with supported text and document formats
- Optional local Strata model preload check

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

### Requirements

- Python 3 (>=3.10) `python`
- PyGObject (>=3.51.0) `python-gobject`
- GTK4 (>= 4.17.5) `gtk4`
- libadwaita (>= 1.7.0) `libadwaita`
- libsoup (>= 3.0) `libsoup`
- libsecret
- libspelling
- GStreamer 1.0 `gstreamer`
- Meson `meson`
- Ninja `ninja`
- gTTS `python-gtts`
- Beautiful Soup `python-beautifulsoup4`

If official packages are not available for any of the python dependencies, you can install them from pip:

```bash
pip install gtts
```

### Building from Git

```bash
git clone --recurse-submodules https://github.com/dialect-app/dialect.git
cd dialect
meson builddir --prefix=/usr/local
sudo ninja -C builddir install
```

For testing and development purposes, you may run a local build:

```bash
git clone --recurse-submodules https://github.com/dialect-app/dialect.git
cd dialect
meson builddir
meson configure builddir -Dprefix=$(pwd)/builddir/testdir
ninja -C builddir install
ninja -C builddir run
```

## Contributing

Pull requests are welcome. For major changes, please open an issue first to discuss what you would like to change.

### Translations

Dialect has already been translated into many languages (see the [translations repository](https://github.com/dialect-app/po/blob/main/README.md) file). Please help translate Dialect into more languages through [Weblate](https://hosted.weblate.org/engage/dialect/).

<a href="https://hosted.weblate.org/engage/dialect/">
<img src="https://hosted.weblate.org/widgets/dialect/-/dialect/multi-auto.svg" alt="Translation status" />
</a>

## Strata local translation

1. Install and start [Strata](https://github.com/Niko1221/Strata) on your machine. Its default OpenAI-compatible API endpoint is `http://127.0.0.1:8080/v1`.
2. Load a model. This fork's default is `qwen4-35b-a3b`, the Qwen4 model from `/mnt/ssd/Strata` (see `ModelFile` for the local preset). You can change the model name in Dialect's provider settings.
3. In Dialect, open **Preferences → Translation Provider** and select **Strata (Local AI)**. Set the endpoint and model name if needed.

The provider uses Strata's `/v1/chat/completions` endpoint. Automatic detection distinguishes English and Ukrainian only. This backend keeps the model resident on the Strata server; Dialect does not unload it.

## About this fork

This repository adds Strata integration to [upstream Dialect](https://github.com/dialect-app/dialect). For upstream releases, packages, translations, and general project information, see the upstream project. This fork is licensed under the same [GPL-3.0-or-later license](LICENSE).

## License

[GNU General Public License 3 or later](https://www.gnu.org/licenses/gpl-3.0.en.html)
