#!/bin/sh
# Build the GitHub Pages site into build/site (or $1): web/site, cobmigrate compiled to
# WebAssembly, and data.json with the evidence, the test programs and the examples.
set -eu
cd "$(dirname "$0")/../.."
OUT=${1:-build/site}
rustup target list --installed 2>/dev/null | grep -q wasm32-unknown-unknown || rustup target add wasm32-unknown-unknown
cargo build --release --locked --target wasm32-unknown-unknown -p cobmigrate-web
rm -rf "$OUT"
mkdir -p "$OUT"
cp -R web/site/. "$OUT/"
rm -rf "$OUT/examples"
cp target/wasm32-unknown-unknown/release/cobmigrate_web.wasm "$OUT/cobmigrate.wasm"
python3 - "$OUT" <<'PY'
import glob, json, os, sys

def read(p):
    with open(p, encoding="utf-8") as f:
        return f.read()

titles = {"1-micro-focus": "Micro Focus", "2-ibm-z-os": "IBM z/OS", "3-os-vs-1974": "OS/VS COBOL, 1974", "4-portable": "Portable already"}
programs = {}
for p in sorted(glob.glob("tests/rules/*.cbl")):
    fixed = p[:-4] + ".fixed"
    programs[os.path.basename(p)[:-4]] = {"before": read(p), "after": read(fixed) if os.path.exists(fixed) else None}
data = {
    "examples": [{"id": k, "title": t, "source": read(f"web/site/examples/{k}.cbl")} for k, t in titles.items()],
    "programs": programs,
    "evidence": json.loads(read("data/evidence.json")),
    "projects": json.loads(read("data/projects.json")),
}
with open(os.path.join(sys.argv[1], "data.json"), "w", encoding="utf-8") as f:
    json.dump(data, f, ensure_ascii=False, separators=(",", ":"))
PY
ls -l "$OUT"/cobmigrate.wasm "$OUT"/data.json
