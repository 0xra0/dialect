#!/usr/bin/env python3
"""Generate tokenizer fixtures from the installed gTTS so the Rust port can be
checked against the real implementation. Run from the repo root:
  python3 rust/crates/dialect-shell/tools/gen_tokenize_fixture.py

The fixture calls gTTS `_tokenize` (the method the provider actually uses),
not the raw tokenizer, so the length check and `_clean_tokens` are covered.
"""
import json
import pathlib

from gtts.tts import gTTS
from gtts.utils import _minimize

OUT = pathlib.Path(__file__).resolve().parents[3] / "crates/dialect-providers/tests/fixtures"
OUT.mkdir(parents=True, exist_ok=True)

# `_tokenize` only splits when the text is longer than 100 characters.
LONG = (
    "Dr. Smith went to Washington. He arrived at 10:30. Then he left! "
    "Что это? Это неверно! Мы уходим. Українська мова дуже гарна… чи не так？ "
    "Wait, what?! Really... yes; no. Ива, Ивана, Иван.\nНовая строка без точки "
    "Esq. Smith met Mr. Bean at 5:45 p.m., and left. «Цитата» — сказав він. Далі??? "
    "1.2 3.4 5.6 don't split decimals. ¡Hola! ¿Qué tal? 中文。测试，标点：号；分号 "
    "a, b, c; d: e. AH! То есть нет? prof. X and mrs. Y and st. Z. trailing spaces in.  between   words "
    "Last sentence without stop and then some more words to push it over the limit, honestly."
)
MEDIUM = "Dr. Smith went to Washington. He arrived at 10:30. Then he left!"

inputs = [
    LONG,
    MEDIUM,
    "Hello world.",
    "Что это? Это неверно! Мы уходим.",
    "Wait, what?! Really... yes; no.",
    "«Цитата» — сказав він. Далі???",
    "  leading and trailing   ",
    "...",
    "!!",
    "",
    "a" * 300,
    "word-\nwrapped text. more text",
]


def tokenize(text):
    if not text.strip():
        # gTTS asserts on empty text; `fetch_token` never reaches the request
        # in that case, so record the empty result.
        return []
    tts = gTTS(text, lang="en", lang_check=False)
    return tts._tokenize(text)


cases = [{"input": i, "chars": len(i), "tokens": tokenize(i)} for i in inputs]
(OUT / "tokenize.json").write_text(json.dumps(cases, ensure_ascii=False, indent=1))

chunks = []
for text, max_size in [
    ("The quick brown fox jumps over the lazy dog. " * 4, 100),
    ("one two three four five six seven eight nine ten", 20),
    ("averylongwordwithoutspacesatall", 10),
    (" leading space then words to split here", 15),
    ("Привіт світ це тест для розбиття тексту", 12),
    ("x" * 250, 100),
]:
    chunks.append({"input": text, "max": max_size, "chunks": _minimize(text, " ", max_size)})
(OUT / "minimize.json").write_text(json.dumps(chunks, ensure_ascii=False, indent=1))

print("wrote", len(cases), "tokenize cases and", len(chunks), "minimize cases")
