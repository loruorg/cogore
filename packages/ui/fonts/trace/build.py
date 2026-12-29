#!/usr/bin/env python3
"""Build the Trace typeface from glyphs.json.

Each glyph in glyphs.json is a set of skeleton polylines on a unit grid.
This script strokes every polyline with a round pen (round caps and round
joins), unions the strokes into clean TrueType outlines and writes one font
per weight.

Usage:
    python build.py              # write Trace-*.woff2 next to this file
    python build.py --ttf DIR    # also write Trace-*.ttf into DIR
    python build.py --check      # validate glyphs.json, write nothing

Requires: fonttools, skia-pathops, brotli.
"""

from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

import pathops
from fontTools.feaLib.builder import addOpenTypeFeaturesFromString
from fontTools.fontBuilder import FontBuilder
from fontTools.misc.timeTools import timestampFromString
from fontTools.pens.areaPen import AreaPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import newTable

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "glyphs.json"

# Fixed timestamp so that every build writes the same bytes.
TIMESTAMP = timestampFromString("Thu Jan  1 00:00:00 2026")

LICENSE_TEXT = (
    "This Font Software is licensed under the SIL Open Font License, Version 1.1. "
    "This license is available with a FAQ at: https://openfontlicense.org"
)
LICENSE_URL = "https://openfontlicense.org"

# Quadratic arcs of 22.5 degrees keep round caps and joins smooth at large sizes.
ARC_STEP = math.pi / 8


class SourceError(Exception):
    pass


# ---------------------------------------------------------------------------
# Source model


class Source:
    def __init__(self, data: dict):
        self.data = data
        self.unit = float(data["unit"])
        self.metrics = data["metrics"]
        self.weights = data["weights"]
        self.spacing = data["spacing"]
        self.dot_scale = float(data.get("dotScale", 1.0))
        self.glyphs: dict = data["glyphs"]
        # Mark glyphs are drawing parts only. They do not go into the font.
        self.order = [n for n, g in self.glyphs.items() if not g.get("mark")]
        if self.order[0] != ".notdef":
            raise SourceError("The first glyph must be .notdef")
        self.validate()

    # -- checks ------------------------------------------------------------

    def validate(self) -> None:
        seen_codes: dict[int, str] = {}
        for name, g in self.glyphs.items():
            for code in g.get("u", []):
                cp = int(code, 16)
                if cp in seen_codes:
                    raise SourceError(f"U+{code} is mapped twice ({seen_codes[cp]}, {name})")
                seen_codes[cp] = name
            if "base" in g and g["base"] not in self.glyphs:
                raise SourceError(f"{name}: unknown base {g['base']}")
            for mark in g.get("marks", []):
                if mark[0] not in self.glyphs:
                    raise SourceError(f"{name}: unknown mark {mark[0]}")
            for line in g.get("p", []):
                self.check_line(name, line)
            if not g.get("mark") and "adv" not in g and "base" not in g:
                raise SourceError(f"{name}: needs adv or base")
        for name in self.glyphs:
            self.resolve_advance(name)

    @staticmethod
    def check_line(name: str, line: list) -> None:
        if not line:
            raise SourceError(f"{name}: empty polyline")
        for (x0, y0), (x1, y1) in zip(line, line[1:]):
            dx, dy = x1 - x0, y1 - y0
            if abs(dx) < 1e-9 and abs(dy) < 1e-9:
                raise SourceError(f"{name}: repeated point {x0},{y0}")
            if not (abs(dx) < 1e-9 or abs(dy) < 1e-9 or abs(abs(dx) - abs(dy)) < 1e-9):
                raise SourceError(f"{name}: segment {x0},{y0} to {x1},{y1} is not 0, 45 or 90 degrees")

    # -- geometry ----------------------------------------------------------

    def resolve_advance(self, name: str, depth: int = 0) -> tuple[float, float]:
        if depth > 8:
            raise SourceError(f"{name}: base chain is too deep")
        g = self.glyphs[name]
        if g.get("mark") and "adv" not in g:
            return 0.0, 0.0
        if "adv" in g:
            return float(g["adv"]), float(g.get("lsb", 0))
        return self.resolve_advance(g["base"], depth + 1)

    def skeleton(self, name: str, mark_shift: float, depth: int = 0) -> list[list[tuple[float, float]]]:
        """Return the polylines of a glyph in body coordinates (before lsb)."""
        g = self.glyphs[name]
        lines: list[list[tuple[float, float]]] = []
        if "base" in g:
            lines.extend(self.skeleton(g["base"], mark_shift, depth + 1))
        for line in g.get("p", []):
            lines.append([(float(x), float(y)) for x, y in line])
        for mark in g.get("marks", []):
            mark_name, dx, dy = mark[0], float(mark[1]), float(mark[2])
            # Marks above a letter move with the stroke so the gap stays even.
            # Attached marks (cedilla, ogonek) touch the letter and stay put.
            if self.glyphs[mark_name].get("mark") == "above":
                dy += mark_shift
            for line in self.skeleton(mark_name, mark_shift, depth + 1):
                lines.append([(x + dx, y + dy) for x, y in line])
        return lines


# ---------------------------------------------------------------------------
# Stroking


def _arc(path: pathops.Path, cx: float, cy: float, r: float, a0: float, a1: float) -> None:
    """Append a counter-clockwise arc from angle a0 to a1 as quadratic curves."""
    steps = max(1, round((a1 - a0) / ARC_STEP))
    step = (a1 - a0) / steps
    k = r / math.cos(step / 2)
    for i in range(steps):
        mid = a0 + (i + 0.5) * step
        end = a0 + (i + 1) * step
        path.quadTo(
            cx + k * math.cos(mid),
            cy + k * math.sin(mid),
            cx + r * math.cos(end),
            cy + r * math.sin(end),
        )


def add_capsule(path: pathops.Path, a: tuple[float, float], b: tuple[float, float], r: float) -> None:
    ax, ay = a
    bx, by = b
    theta = math.atan2(by - ay, bx - ax)
    nx, ny = math.sin(theta), -math.cos(theta)  # right-hand normal
    path.moveTo(ax + nx * r, ay + ny * r)
    path.lineTo(bx + nx * r, by + ny * r)
    _arc(path, bx, by, r, theta - math.pi / 2, theta + math.pi / 2)
    path.lineTo(ax - nx * r, ay - ny * r)
    _arc(path, ax, ay, r, theta + math.pi / 2, theta + 3 * math.pi / 2)
    path.close()


def add_dot(path: pathops.Path, c: tuple[float, float], r: float) -> None:
    cx, cy = c
    path.moveTo(cx + r, cy)
    _arc(path, cx, cy, r, 0.0, 2 * math.pi)
    path.close()


def outline(lines, stroke: float, dot_scale: float, unit: float, shift_x: float) -> pathops.Path:
    path = pathops.Path()
    r = stroke * unit / 2
    for line in lines:
        pts = [((x + shift_x) * unit, y * unit) for x, y in line]
        if len(pts) == 1:
            add_dot(path, pts[0], r * dot_scale)
            continue
        for a, b in zip(pts, pts[1:]):
            add_capsule(path, a, b, r)
    path.simplify(fix_winding=True, keep_starting_points=False, clockwise=True)
    return drop_specks(path)


# Where a 45 degree chamfer meets a stem, the pen nearly fills the small
# triangle between them. In thin weights a speck of a hole can stay. Remove it.
SPECK_AREA = 1500.0


def drop_specks(path: pathops.Path) -> pathops.Path:
    contours = list(path.contours)
    keep = [c for c in contours if c.clockwise or abs(c.area) >= SPECK_AREA]
    if len(keep) == len(contours):
        return path
    clean = pathops.Path()
    for c in keep:
        clean.addPath(c)
    return clean


# ---------------------------------------------------------------------------
# Features


def feature_code(src: Source) -> str:
    unit = src.unit
    out = [
        "languagesystem DFLT dflt;",
        "languagesystem latn dflt;",
        "languagesystem latn TRK;",
        "languagesystem cyrl dflt;",
        "languagesystem grek dflt;",
        "",
    ]
    kern = src.data.get("kerning", {})
    classes = kern.get("classes", {})
    for cname, members in classes.items():
        for m in members:
            if m not in src.glyphs:
                raise SourceError(f"kerning class {cname}: unknown glyph {m}")
        out.append(f"@{cname} = [{' '.join(members)}];")
    out.append("")

    def side(token: str) -> str:
        if token.startswith("@"):
            if token[1:] not in classes:
                raise SourceError(f"unknown kerning class {token}")
            return token
        if token not in src.glyphs:
            raise SourceError(f"kerning: unknown glyph {token}")
        return token

    pairs = kern.get("pairs", [])
    if pairs:
        out.append("feature kern {")
        # Glyph to glyph pairs first, then class pairs.
        ordered = sorted(pairs, key=lambda p: (p[0].startswith("@") or p[1].startswith("@")))
        for left, right, value in ordered:
            out.append(f"    pos {side(left)} {side(right)} {round(value * unit)};")
        out.append("} kern;")
        out.append("")

    # Other features are short feature-file rules kept in glyphs.json.
    for tag, rules in src.data.get("features", {}).items():
        if isinstance(rules, str):
            rules = [rules]
        out.append(f"feature {tag} {{")
        out.extend(f"    {rule}" for rule in rules)
        out.append(f"}} {tag};")
        out.append("")

    marks = [n for n in src.order if src.glyphs[n].get("combining")]
    bases = [n for n in src.order if n not in marks and n != ".notdef"]
    out.append("table GDEF {")
    out.append(f"    GlyphClassDef [{' '.join(bases)}], , [{' '.join(marks)}], ;")
    out.append("} GDEF;")
    return "\n".join(out) + "\n"


# ---------------------------------------------------------------------------
# Font assembly


def build_weight(src: Source, style: str) -> FontBuilder:
    w = src.weights[style]
    stroke = float(w["stroke"])
    unit = src.unit
    base_stroke = float(src.spacing["baseStroke"])
    sb_delta = (stroke - base_stroke) * float(src.spacing["factor"])
    mark_shift = (stroke - base_stroke) * float(src.spacing.get("markFactor", 1.0))

    glyph_order = src.order
    glyphs = {}
    metrics = {}
    cmap = {}
    y_max = 0.0
    y_min = 0.0
    for name in glyph_order:
        g = src.glyphs[name]
        adv, lsb = src.resolve_advance(name)
        if adv > 0:
            adv_w = adv + 2 * sb_delta
            shift = lsb + sb_delta
        else:
            adv_w = adv
            shift = lsb
        lines = src.skeleton(name, mark_shift)
        pen = TTGlyphPen(None)
        if name == ".notdef":
            draw_notdef(pen, src, stroke, adv_w)
        elif lines:
            dot_scale = float(g.get("dotScale", src.dot_scale))
            path = outline(lines, stroke, dot_scale, unit, shift)
            check_direction(name, path)
            path.draw(pen)
        glyph = pen.glyph()
        glyphs[name] = glyph
        metrics[name] = [round(adv_w * unit), 0]
        for code in g.get("u", []):
            cmap[int(code, 16)] = name

    fb = FontBuilder(int(src.data["unitsPerEm"]), isTTF=True)
    fb.font.recalcTimestamp = False
    fb.setupGlyphOrder(glyph_order)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glyphs)
    glyf = fb.font["glyf"]
    for name in glyph_order:
        gl = glyf[name]
        gl.recalcBounds(glyf)
        lsb = gl.xMin if gl.numberOfContours != 0 else 0
        metrics[name][1] = lsb
        if gl.numberOfContours != 0:
            y_max = max(y_max, gl.yMax)
            y_min = min(y_min, gl.yMin)
    fb.setupHorizontalMetrics({k: tuple(v) for k, v in metrics.items()})

    m = src.metrics
    asc = round(m["typoAscender"] * unit)
    desc = round(m["typoDescender"] * unit)
    gap = round(m.get("typoLineGap", 0) * unit)
    fb.setupHorizontalHeader(ascent=asc, descent=desc, lineGap=gap)

    family = src.data["family"]
    version = src.data["version"]
    ribbi = style in ("Regular", "Bold")
    ps_name = f"{family}-{style}"
    names = {
        "copyright": src.data["copyright"],
        "familyName": family if ribbi else f"{family} {style}",
        "styleName": style if ribbi else "Regular",
        "uniqueFontIdentifier": f"{version};NONE;{ps_name}",
        "fullName": f"{family} {style}",
        "version": f"Version {version}",
        "psName": ps_name,
        "licenseDescription": LICENSE_TEXT,
        "licenseInfoURL": LICENSE_URL,
    }
    if not ribbi:
        names["typographicFamily"] = family
        names["typographicSubfamily"] = style
    fb.setupNameTable(names, mac=False)

    fs_selection = 1 << 7  # USE_TYPO_METRICS
    fs_selection |= (1 << 5) if style == "Bold" else (1 << 6)
    fb.setupOS2(
        version=4,
        usWeightClass=int(w["class"]),
        usWidthClass=5,
        fsType=0,
        fsSelection=fs_selection,
        achVendID="NONE",
        sTypoAscender=asc,
        sTypoDescender=desc,
        sTypoLineGap=gap,
        usWinAscent=max(asc, math.ceil(y_max)),
        usWinDescent=max(-desc, math.ceil(-y_min)),
        sxHeight=round(m["x"] * unit),
        sCapHeight=round(m["cap"] * unit),
        usDefaultChar=0,
        usBreakChar=32,
        usMaxContext=2,
        ySubscriptXSize=650,
        ySubscriptYSize=600,
        ySubscriptYOffset=75,
        ySuperscriptXSize=650,
        ySuperscriptYSize=600,
        ySuperscriptYOffset=350,
        yStrikeoutSize=round(stroke * unit),
        yStrikeoutPosition=round(m["x"] * unit / 2),
    )
    fb.setupPost(
        keepGlyphNames=False,
        underlinePosition=-round(1.5 * unit),
        underlineThickness=round(stroke * unit),
    )
    fb.setupHead(
        unitsPerEm=int(src.data["unitsPerEm"]),
        fontRevision=float(version),
        created=TIMESTAMP,
        modified=TIMESTAMP,
        macStyle=1 if style == "Bold" else 0,
        lowestRecPPEM=8,
    )
    fb.setupMaxp()
    gasp = newTable("gasp")
    gasp.version = 1
    gasp.gaspRange = {0xFFFF: 0x000F}
    fb.font["gasp"] = gasp

    addOpenTypeFeaturesFromString(fb.font, feature_code(src))

    os2 = fb.font["OS/2"]
    os2.recalcAvgCharWidth(fb.font)
    os2.recalcUnicodeRanges(fb.font)
    os2.recalcCodePageRanges(fb.font)
    return fb


def draw_notdef(pen, src: Source, stroke: float, adv: float) -> None:
    unit = src.unit
    path = pathops.Path()
    r = stroke * unit / 2
    x0 = (adv - 4) / 2 * unit
    x1 = x0 + 4 * unit
    y1 = src.metrics["cap"] * unit
    corners = [(x0, 0), (x1, 0), (x1, y1), (x0, y1), (x0, 0)]
    for a, b in zip(corners, corners[1:]):
        add_capsule(path, a, b, r)
    path.simplify(fix_winding=True, keep_starting_points=False, clockwise=True)
    path.draw(pen)


def check_direction(name: str, path: pathops.Path) -> None:
    pen = AreaPen()
    path.draw(pen)
    # TrueType outer contours run clockwise, so the signed area is negative.
    if pen.value > 0:
        raise SourceError(f"{name}: outline direction is not clockwise")


# ---------------------------------------------------------------------------
# Specimen


SPECIMEN = HERE / "specimen.html"
GRID_OPEN = "<!-- glyphs -->"
GRID_CLOSE = "<!-- /glyphs -->"


def glyph_grid(src: Source) -> str:
    cells = []
    codes = sorted(
        (int(code, 16), name)
        for name, g in src.glyphs.items()
        for code in g.get("u", [])
    )
    for cp, name in codes:
        if cp <= 0x20 or cp in (0x00A0, 0x00AD, 0x2007, 0x2009, 0x202F):
            continue
        text = f"&#x{cp:04X};"
        if src.glyphs[name].get("combining"):
            text = "&#x00A0;" + text
        cells.append(f'<span title="U+{cp:04X}">{text}</span>')
    for name, feature in (("zero.slash", "zero"),):
        if name in src.glyphs:
            cells.append(f'<span title="{name}" style="font-feature-settings: \'{feature}\'">0</span>')
    lines = ["".join(cells[i : i + 12]) for i in range(0, len(cells), 12)]
    return "\n".join(lines)


def update_specimen(src: Source) -> None:
    """Refresh the glyph grids in specimen.html so they match glyphs.json."""
    if not SPECIMEN.exists():
        return
    text = SPECIMEN.read_text("utf-8")
    grid = glyph_grid(src)
    parts = text.split(GRID_OPEN)
    out = [parts[0]]
    for part in parts[1:]:
        _, sep, rest = part.partition(GRID_CLOSE)
        if not sep:
            raise SourceError("specimen.html: glyph grid marker is not closed")
        out.append(f"{GRID_OPEN}\n{grid}\n{GRID_CLOSE}{rest}")
    new = "".join(out)
    if new != text:
        SPECIMEN.write_text(new, "utf-8")


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--ttf", type=Path, help="also write TTF files into this folder")
    parser.add_argument("--out", type=Path, default=HERE, help="folder for the woff2 files")
    parser.add_argument("--check", action="store_true", help="validate glyphs.json only")
    parser.add_argument("--weights", nargs="*", help="build only these weights")
    args = parser.parse_args(argv)

    try:
        src = Source(json.loads(SOURCE.read_text("utf-8")))
        if args.check:
            print(f"glyphs.json is valid: {len(src.order)} glyphs")
            return 0
        for style in args.weights or list(src.weights):
            fb = build_weight(src, style)
            font = fb.font
            if args.ttf:
                args.ttf.mkdir(parents=True, exist_ok=True)
                font.flavor = None
                font.save(args.ttf / f"{src.data['family']}-{style}.ttf")
            font.flavor = "woff2"
            target = args.out / f"{src.data['family']}-{style}.woff2"
            font.save(target)
            print(f"{target.name}: {len(src.order)} glyphs, {target.stat().st_size} bytes")
        update_specimen(src)
    except SourceError as err:
        print(f"error: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
