// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in test against the network Google TTS provider.
//! Run with `cargo test -p dialect-shell --test real_tts -- --ignored`.

use dialect_providers::modules::google::GoogleProvider;
use dialect_providers::Provider;
use gstreamer::prelude::*;

#[test]
#[ignore = "requires network access for Google TTS"]
fn google_tts_produces_audio_file() {
    glib::MainContext::new().block_on(async {
        let mut provider = GoogleProvider::new();
        provider.init_tts().await.expect("Google init_tts");
        let path = provider
            .speech("Hello world", "en")
            .await
            .expect("Google speech request");
        let metadata = std::fs::metadata(&path).expect("speech file exists");
        assert!(metadata.len() > 1024, "speech file unexpectedly small: {metadata:?}");
        println!("speech file: {} ({} bytes)", path.display(), metadata.len());

        // Verify the generated mp3 is decodable by the same GStreamer
        // playbin used by the UI, using a fakesink to avoid needing an audio
        // device in headless test environments.
        let _ = gstreamer::init();
        let playbin = gstreamer::ElementFactory::make("playbin")
            .build()
            .expect("playbin");
        let sink = gstreamer::ElementFactory::make("fakesink")
            .build()
            .expect("fakesink");
        playbin.set_property("audio-sink", sink);
        playbin.set_property("uri", format!("file://{}", path.display()));
        let bus = playbin.bus().expect("playbin bus");
        playbin.set_state(gstreamer::State::Playing).expect("play state");
        let message = bus.timed_pop_filtered(
            Some(gstreamer::ClockTime::from_seconds(10)),
            &[gstreamer::MessageType::Eos, gstreamer::MessageType::Error],
        );
        assert_eq!(
            message.map(|m| m.type_()),
            Some(gstreamer::MessageType::Eos),
            "GStreamer did not reach EOS playing the TTS file"
        );
        let _ = playbin.set_state(gstreamer::State::Null);

        let _ = std::fs::remove_file(&path);
    });
}
