#!/usr/bin/env python3
"""Write the common CJK character base from pinned local standard data. No network access.

base-zh.txt: level 1 of the Table of General Standard Chinese Characters (3,500, Unihan kTGH)
             plus GB 2312 level 1 (3,755).
base-ja.txt: all kana plus the joyo kanji (Unihan kJoyoKanji).
base-ko.txt: the 2,350 Hangul syllables of KS X 1001 plus Hangul compatibility jamo.
All three also get CJK symbols and punctuation and the half-width and full-width forms.
Only characters that the pinned Noto CJK source maps are written.
"""
import argparse
import hashlib
import json
import zipfile
from pathlib import Path

from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
SHARED = [*range(0x3001, 0x3040), *range(0xFF01, 0xFFEF)]


def unihan(path, field):
    with zipfile.ZipFile(path) as archive:
        for name in sorted(archive.namelist()):
            for line in archive.read(name).decode("utf-8").splitlines():
                parts = line.split("\t")
                if len(parts) == 3 and parts[1] == field:
                    yield int(parts[0][2:], 16), parts[2]


def codec_rows(codec, first_row, last_row):
    chars = set()
    for lead in range(first_row, last_row + 1):
        for trail in range(0xA1, 0xFF):
            try:
                chars.add(ord(bytes([lead, trail]).decode(codec)))
            except UnicodeDecodeError:
                pass
    return chars


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-dir", type=Path, required=True)
    args = parser.parse_args()
    manifest = json.loads((HERE / "manifest.json").read_text())
    data = args.source_dir / manifest["baseData"]["file"]
    if hashlib.sha256(data.read_bytes()).hexdigest() != manifest["baseData"]["sourceSha256"]:
        raise SystemExit(f"Source hash mismatch: {data.name}")
    tgh = {code for code, value in unihan(data, "kTGH") if int(value.split(":")[1]) <= 3500}
    joyo = set()
    for code, value in unihan(data, "kJoyoKanji"):
        joyo.add(code)
        if value.startswith("U+"):
            joyo.add(int(value[2:], 16))
    kana = [*range(0x3041, 0x3097), *range(0x3099, 0x3100), *range(0x31F0, 0x3200)]
    sets = {
        "zh": tgh | codec_rows("gb2312", 0xB0, 0xD7),
        "ja": joyo | set(kana),
        "ko": codec_rows("euc_kr", 0xB0, 0xC8) | set(range(0x3131, 0x318F)),
    }
    for entry in manifest["fonts"]:
        if entry["locale"] not in sets:
            continue
        cmap = TTFont(args.source_dir / entry["sourceFile"], lazy=True).getBestCmap()
        chars = sorted((sets[entry["locale"]] | set(SHARED)) & set(cmap))
        lines = ["".join(map(chr, chars[i : i + 64])) for i in range(0, len(chars), 64)]
        (HERE / f"base-{entry['locale']}.txt").write_text("\n".join(lines) + "\n")
        print(f"base-{entry['locale']}.txt: {len(chars)} characters")


if __name__ == "__main__":
    main()
