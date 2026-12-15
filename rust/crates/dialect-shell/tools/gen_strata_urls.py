#!/usr/bin/env python3
"""Emit the Strata URL oracle fixture from `dialect/providers/modules/strata.py`.
Run from the repo root: python3 rust/crates/dialect-shell/tools/gen_strata_urls.py"""
import json, pathlib, re

ROOT = pathlib.Path(__file__).resolve().parents[3]
src = (ROOT / "dialect/providers/modules/strata.py").read_text()
body = re.search(r'def _url_for\(host: str, path: str\) -> str:\n(.*?)\n\n    def _url', src, re.S).group(1)
ns = {}
exec("def url_for(host, path):\n" + body, ns)

cases = ["localhost:8080", "localhost:8080/", "https://example.com", "http://127.0.0.1:8000/",
         "example.com:443", "localhost:18080/v1", "https://x/v1/", ""]
out = {h: [ns["url_for"](h, "/models"), ns["url_for"](h, "/chat/completions")] for h in cases}
(ROOT / "rust/crates/dialect-providers/tests/fixtures/strata_urls.json").write_text(json.dumps(out, indent=1))
print("wrote", len(out), "hosts")
