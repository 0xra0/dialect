// Copyright 2021 gTTS contributors
// SPDX-License-Identifier: MIT

//! Port of the parts of `gtts.tokenizer` and `gtts.utils` that the Google
//! provider's speech path uses.
//!
//! gTTS splits text longer than 100 characters into request-sized chunks by
//! running four sequential regex pre-processors, then one combined tokenizer
//! regex built from four cases. The Python provider depends on gTTS for this,
//! so the Rust port reproduces the same patterns, including the lookbehinds
//! (`fancy-regex` is used because `regex` has no lookbehind support).

use std::sync::OnceLock;

use fancy_regex::Regex;

/// `symbols.ALL_PUNC`.
const ALL_PUNC: &str = "?!？！.,¡()[]¿…‥،;:—。，、：\n";
const TONE_MARKS: &str = "?!？！";
const PERIOD_COMMA: &str = ".,";
const COLON: &str = ":";
const ABBREVIATIONS: &[&str] = &["dr", "jr", "mr", "mrs", "ms", "msgr", "prof", "sr", "st"];
const SUB_PAIRS: &[(&str, &str)] = &[("Esq.", "Esquire")];

fn esc(s: &str) -> String {
    fancy_regex::escape(s).into_owned()
}

/// `pre_processors.tone_marks`: ensure whitespace follows tone marks.
fn pp_tone_marks(text: &str) -> String {
    let mut out = text.to_string();
    for mark in TONE_MARKS.chars() {
        let re = Regex::new(&format!(r"(?<={})", esc(&mark.to_string()))).expect("valid regex");
        out = re.replace_all(&out, " ").into_owned();
    }
    out
}

/// `pre_processors.end_of_line`: remove `<hyphen><newline>`.
fn pp_end_of_line(text: &str) -> String {
    text.replace("-\n", "")
}

/// `pre_processors.abbreviations`: drop the period after known abbreviations.
fn pp_abbreviations(text: &str) -> String {
    let mut out = text.to_string();
    for abbr in ABBREVIATIONS {
        let re = Regex::new(&format!(r"(?i)(?<={abbr})(?=\.).")).expect("valid regex");
        out = re.replace_all(&out, "").into_owned();
    }
    out
}

/// `pre_processors.word_sub`.
fn pp_word_sub(text: &str) -> String {
    let mut out = text.to_string();
    for (search, repl) in SUB_PAIRS {
        let re = Regex::new(&format!("(?i){}", esc(search))).expect("valid regex");
        out = re.replace_all(&out, *repl).into_owned();
    }
    out
}

fn preprocess(text: &str) -> String {
    let text = text.trim();
    let text = pp_tone_marks(text);
    let text = pp_end_of_line(&text);
    let text = pp_abbreviations(&text);
    pp_word_sub(&text)
}

/// `Tokenizer([tone_marks, period_comma, colon, other_punctuation]).run`.
///
/// Cases are joined with `|` and compiled case-insensitively, exactly as
/// `Tokenizer._compile` does.
fn tokenizer() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let mut alts: Vec<String> = Vec::new();

        // tone_marks(): `(?<={mark}).`
        for mark in TONE_MARKS.chars() {
            alts.push(format!(r"(?<={}).", esc(&mark.to_string())));
        }
        // period_comma(): `(?<!\.[a-z]){punc} `
        for p in PERIOD_COMMA.chars() {
            alts.push(format!(r"(?<!\.[a-z]){} ", esc(&p.to_string())));
        }
        // colon(): `(?<!\d):`
        for c in COLON.chars() {
            alts.push(format!(r"(?<!\d){}", esc(&c.to_string())));
        }
        // other_punctuation(): remaining ALL_PUNC characters.
        for c in ALL_PUNC.chars() {
            if TONE_MARKS.contains(c) || PERIOD_COMMA.contains(c) || COLON.contains(c) {
                continue;
            }
            alts.push(esc(&c.to_string()));
        }

        Regex::new(&format!("(?i){}", alts.join("|"))).expect("valid tokenizer regex")
    })
}

/// Python `_clean_tokens`: strip, and drop tokens made only of punctuation or
/// whitespace.
fn clean_tokens(tokens: impl IntoIterator<Item = String>) -> Vec<String> {
    tokens
        .into_iter()
        .filter(|t| !is_punct_or_space_only(t))
        .map(|t| t.trim().to_string())
        .collect()
}

fn is_punct_or_space_only(token: &str) -> bool {
    token.chars().all(|c| c.is_whitespace() || ALL_PUNC.contains(c))
}

/// gTTS `GOOGLE_TTS_MAX_CHARS`.
pub const MAX_CHARS: usize = 100;

/// gTTS `_tokenize`, including the short-text early return.
///
/// Text up to `MAX_CHARS` characters is passed through untouched; only longer
/// text is pre-processed, tokenized and minimised.
pub fn sentence_tokenize(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    // gTTS pre-processes first, then only tokenizes text over MAX_CHARS.
    let processed = preprocess(text);
    if processed.chars().count() <= MAX_CHARS {
        // `_clean_tokens` runs on this path too: it strips each token and
        // drops tokens made only of punctuation or whitespace.
        return clean_tokens(vec![processed]);
    }
    let raw: Vec<String> = tokenizer().split(&processed).filter_map(Result::ok).map(str::to_string).collect();
    let mut minimized = Vec::new();
    for token in raw {
        minimized.extend(minimize(&token, " ", MAX_CHARS));
    }
    clean_tokens(minimized)
}

/// gTTS `_minimize`: recursive split at the last delimiter before `max_size`,
/// else a hard cut, walking `the_string[idx:]` until every chunk fits.
pub fn minimize(text: &str, delim: &str, max_size: usize) -> Vec<String> {
    let mut text = text;
    if let Some(rest) = text.strip_prefix(delim) {
        text = rest;
    }
    if text.chars().count() > max_size {
        let window: String = text.chars().take(max_size).collect();
        // Python indexes a str, so cut on a char boundary; the window is a
        // valid prefix of `text`.
        let idx = window.rfind(delim).unwrap_or(window.len());
        let (head, tail) = text.split_at(idx);
        let mut out = vec![head.to_string()];
        out.extend(minimize(tail, delim, max_size));
        out
    } else {
        vec![text.to_string()]
    }
}
