#!/usr/bin/env python3
"""Build the checked card fonts from pinned local source files. No network access."""
import argparse
import hashlib
import json
from pathlib import Path

import fontTools
from fontTools import subset
from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LOCALES = ("en", "ru", "de", "es", "fr", "pt", "it", "tr", "zh", "ja", "ko")
# Renderer proof and test text. Keep in step with crates/render/src and tests.
SAMPLES = {
    "en": "Daily #142 Cogore p99 184 ms 38 USD/mo → ✓ × · ≥ ≤ …",
    "ru": "Задание #142 Проверка системы",
    "zh": "每日挑战系统缓存数据库网络延迟通过测试骨直令乳 每日系统设计结果与安全共享预览",
    "ja": "毎日の課題キャッシュ設計の遅延を減らして成功骨直令乳 毎日の設計で安全な共有結果を確認するシステム"
    " 安全設計で毎日の共有結果を確認する仕組み 記録 <保存> &",
    "ko": "매일 과제 시스템 캐시 데이터베이스 지연 테스트 성공骨直令乳 매일 시스템 설계와 안전한 공유 결과",
}
# Total checked font bytes. See README.md for the reason of this limit.
BUDGET = 5_710_000


def strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, list):
        for item in value:
            yield from strings(item)
    elif isinstance(value, dict):
        for item in value.values():
            yield from strings(item)


def required(locale):
    chars = set("".join(SAMPLES.values()) if locale == "all" else SAMPLES.get(locale, ""))
    chars.update((HERE / "required-glyphs.txt").read_text())
    base = HERE / f"base-{locale}.txt"
    if base.exists():
        chars.update(base.read_text())
    for language in LOCALES if locale == "all" else [locale]:
        paths = [ROOT / "packages/i18n/messages" / f"{language}.json"]
        paths += sorted((ROOT / "packages/content/text" / language).rglob("*.json"))
        for path in paths:
            chars.update("".join(strings(json.loads(path.read_text()))))
    return {ord(char) for char in chars if not char.isspace()}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source-dir", type=Path)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    manifest = json.loads((HERE / "manifest.json").read_text())
    if fontTools.__version__ != manifest["fontTools"]:
        raise SystemExit("Use the exact FontTools version from manifest.json")
    if not args.check:
        if not args.source_dir:
            parser.error("--source-dir is required to build fonts")
        for entry in manifest["fonts"]:
            source = args.source_dir / entry["sourceFile"]
            if digest(source) != entry["sourceSha256"]:
                raise SystemExit(f"Source hash mismatch: {source.name}")
            output = HERE / entry["file"]
            if entry["locale"] == "all" and not entry.get("subset"):
                output.write_bytes(source.read_bytes())
            else:
                font = TTFont(source, recalcTimestamp=False)
                options = subset.Options()
                options.recalc_timestamp = False
                options.layout_features = ["*"]
                options.name_IDs = ["*"]
                options.name_legacy = True
                options.name_languages = ["*"]
                sub = subset.Subsetter(options=options)
                sub.populate(unicodes=(required(entry["locale"]) | set(range(32, 127))) & set(font.getBestCmap()))
                sub.subset(font)
                # A derived subset has its own family and PostScript names.
                for name_id in [1, 3, 4, 6, 16]:
                    font["name"].removeNames(nameID=name_id)
                    name = entry["family"].replace(" ", "") if name_id == 6 else entry["family"]
                    font["name"].setName(name, name_id, 3, 1, 0x409)
                font.save(output, reorderTables=True)
            entry["sha256"] = digest(output)
            entry["bytes"] = output.stat().st_size
            font = TTFont(output)
            entry["version"] = font["name"].getDebugName(5)
        (HERE / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    maps = {}
    total = 0
    for entry in manifest["fonts"]:
        file = HERE / entry["file"]
        if digest(file) != entry["sha256"]:
            raise SystemExit(f"Bundled font hash mismatch: {file.name}")
        total += file.stat().st_size
        maps.setdefault(entry["locale"], set()).update(TTFont(file).getBestCmap())
    if total > BUDGET:
        raise SystemExit(f"Bundled card fonts exceed the {BUDGET} byte budget")
    for locale in LOCALES:
        missing = required(locale) - maps["all"] - maps.get(locale, set())
        if missing:
            raise SystemExit(f"Missing {locale} glyphs: " + ", ".join(f"U+{n:04X}" for n in sorted(missing)))
    for entry in manifest["fonts"]:
        if entry["locale"] in ("zh", "ja", "ko"):
            count = len(TTFont(HERE / entry["file"]).getBestCmap())
            print(f"{entry['file']}: {count} code points, {entry['bytes']} bytes")
    print(f"Bundled fonts cover all {len(LOCALES)} committed locales; {total} of {BUDGET} bytes")


if __name__ == "__main__":
    main()
