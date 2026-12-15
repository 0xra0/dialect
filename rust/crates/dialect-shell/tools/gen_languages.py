#!/usr/bin/env python3
"""Regenerate dialect-providers/src/languages.rs from dialect/define.in.

Run from the repository root: python3 rust/crates/dialect-shell/tools/gen_languages.py
"""
import ast
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[4]
src = (ROOT / "dialect/define.in").read_text()
vals = {}
for node in ast.parse(src).body:
    if isinstance(node, ast.Assign) and isinstance(node.targets[0], ast.Name):
        try:
            vals[node.targets[0].id] = ast.literal_eval(node.value)
        except Exception:
            pass
langs, aliases = vals["LANGUAGES"], vals["LANG_ALIASES"]
rs = lambda s: '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'

out = [
    "// Generated from dialect/define.in by tools/gen_languages.py — do not edit by hand.",
    "// Copyright 2020 Mufeed Ali",
    "// Copyright 2020 Rafael Mardojai CM",
    "// SPDX-License-Identifier: GPL-3.0-or-later",
    "",
    "/// `TRANS_NUMBER` from `dialect.define`: number of translations kept in history.",
    "pub const TRANS_NUMBER: usize = 10;",
    "",
    "/// `LANG_ALIASES` from `dialect.define`.",
    "pub const LANG_ALIASES: &[(&str, &str)] = &[",
]
out += [f"    ({rs(k)}, {rs(v)})," for k, v in aliases.items()]
out += ["];", "", "/// `LANGUAGES` from `dialect.define`, in source order.", "pub const LANGUAGES: &[(&str, &str)] = &["]
out += [f"    ({rs(k)}, {rs(v)})," for k, v in langs.items()]
out += [
    "];",
    "",
    "/// Python `LANGUAGES.get(code)`.",
    "pub fn lang_name(code: &str) -> Option<&'static str> {",
    "    LANGUAGES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)",
    "}",
    "",
    "/// Python `LANG_ALIASES.get(code)`.",
    "pub fn lang_alias(code: &str) -> Option<&'static str> {",
    "    LANG_ALIASES.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)",
    "}",
]
(ROOT / "rust/crates/dialect-providers/src/languages.rs").write_text("\n".join(out) + "\n")
print(f"{len(langs)} languages, {len(aliases)} aliases")
