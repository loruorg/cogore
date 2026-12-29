#!/usr/bin/env python3
"""Download only the pinned official sources. No font is sent to a remote service."""
import hashlib
import json
from pathlib import Path
import sys
import urllib.parse
import urllib.request

if len(sys.argv) != 2:
    raise SystemExit("Usage: python3 crates/render/fonts/fetch.py LOCAL_SOURCE_FOLDER")
output = Path(sys.argv[1])
output.mkdir(parents=True, exist_ok=True)
manifest = json.loads((Path(__file__).parent / "manifest.json").read_text())
base = manifest["baseData"]
if not base["sourceUrl"].startswith("https://www.unicode.org/Public/16.0.0/ucd/"):
    raise SystemExit("Only the pinned Unicode data URL is permitted")
sources = [(entry["sourceFile"], entry["sourceUrl"], entry["sourceSha256"]) for entry in manifest["fonts"]]
for name, source, sha256 in sources:
    url = urllib.parse.urlparse(source)
    parts = url.path.split("/")
    if url.scheme != "https" or url.netloc != "raw.githubusercontent.com" or parts[1] != "notofonts" or len(parts[3]) != 40:
        raise SystemExit("Only pinned official Noto source URLs are permitted")
for name, source, sha256 in [*sources, (base["file"], base["sourceUrl"], base["sourceSha256"])]:
    target = output / name
    if target.exists() and hashlib.sha256(target.read_bytes()).hexdigest() == sha256:
        print(f"Verified {name}: already present")
        continue
    with urllib.request.urlopen(source, timeout=60) as response:
        data = response.read(25_000_001)
    if len(data) > 25_000_000 or hashlib.sha256(data).hexdigest() != sha256:
        raise SystemExit(f"Source hash or size mismatch: {name}")
    target.write_bytes(data)
    print(f"Verified {name}: {len(data)} bytes")
