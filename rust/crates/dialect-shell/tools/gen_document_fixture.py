#!/usr/bin/env python3
"""Generate document-helper fixtures from dialect/documents.py itself."""
import importlib.util, json, pathlib, sys, types

def _repo_root() -> pathlib.Path:
    """Walk up until the reference implementation is found, so the script
    works regardless of where it sits in the tree."""
    here = pathlib.Path(__file__).resolve()
    for candidate in [here, *here.parents]:
        if (candidate / "dialect" / "documents.py").is_file():
            return candidate
    raise SystemExit("run from a checkout containing dialect/documents.py")


ROOT = _repo_root()
# documents.py only needs bs4; stub dialect.define so the import works.
sys.modules.setdefault("dialect", types.ModuleType("dialect"))
define = types.ModuleType("dialect.define"); define.LANG_ALIASES = {}; define.LANGUAGES = {}
sys.modules["dialect.define"] = define
spec = importlib.util.spec_from_file_location("docs", ROOT / "dialect/documents.py")
docs = importlib.util.module_from_spec(spec)
# dataclasses resolves the defining module through sys.modules during exec.
sys.modules["docs"] = docs
spec.loader.exec_module(docs)

texts = [
    ("Short text.", 50),
    ("A" * 120, 100),
    ("The quick brown fox jumps over the lazy dog. " * 6, 100),
    ("Багато слів у реченні без крапки " * 8, 60),
    ("Line one\n\nLine two\n\n\nLine three", 12),
    ("Word " * 40, 25),
    ("Mixed, punctuation; here: and there! Really? Yes.", 30),
    ("leading space then content then trailing   ", 15),
    ("", 10),
    ("exactly ten", 11),
]
splits = [{"text": t, "max": m, "parts": docs.split_for_translation(t, m)} for t, m in texts]

files = ["note.txt", "a.b.md", "noext", "dir/x.json", "weird.", "Über file.csv"]
names = [{"path": p, "dest": "uk", "out": docs.translated_filename(p, "uk")} for p in files]

raws = ["  hello  ", "\n\nworld\r\n", "\t ", "123", "!!!", "x", "  multi word  ", "reál accents "]
segments = []
for r in raws:
    seg = docs._preserving_segment(r, lambda v: None)
    segments.append({"raw": r, "text": None if seg is None else seg.text})

out = {
    "splits": splits,
    "names": names,
    "segments": segments,
    "extensions": list(docs.supported_extensions()),
}
target = ROOT / "rust/crates/dialect-documents/tests/fixtures/helpers.json"
target.parent.mkdir(parents=True, exist_ok=True)
target.write_text(json.dumps(out, ensure_ascii=False, indent=1))
print("wrote", len(splits), "splits,", len(names), "names,", len(segments), "segments,", len(out["extensions"]), "exts")
