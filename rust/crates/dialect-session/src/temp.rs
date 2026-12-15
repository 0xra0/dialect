// Copyright 2026
// SPDX-License-Identifier: GPL-3.0-or-later

//! Temporary media files for text-to-speech playback.
//!
//! The Python app used `NamedTemporaryFile()`, which creates a mode-0600 file
//! and unlinks it on close. Providers here return a path for the player to
//! open, so the file must:
//!   * be created with mode 0600 and `O_EXCL`, so another local user can
//!     neither read the audio nor win the pre-creation race, and
//!   * be removed once playback ends.
//!
//! Audio content is spoken user text, so it is treated as private.

use std::io::Write;
use std::path::PathBuf;

/// Create a private temp file with `contents` and return its path.
pub fn temp_audio_file(contents: &[u8]) -> std::io::Result<PathBuf> {
    let path = std::env::temp_dir().join(format!("dialect-tts-{}.mp3", glib::uuid_string_random()));

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options.open(&path)?;
    if let Err(err) = file.write_all(contents).and_then(|_| file.sync_all()) {
        let _ = std::fs::remove_file(&path);
        return Err(err);
    }
    Ok(path)
}
