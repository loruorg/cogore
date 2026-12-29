# Trace

Trace is the Cogore display face. It is a single-stroke face drawn with one round pen on the same
45 degree grid as the copper traces on the board, so type and board are one system. Use it for the
wordmark, display text, level titles, result lines and board labels. Do not use it for paragraphs.

License: SIL Open Font License 1.1 (see `OFL.txt`). Copyright 2026 The Cogore Authors.

## Files

| File | Purpose |
|---|---|
| `glyphs.json` | Source of truth: skeleton polylines, metrics, spacing, kerning and features. |
| `build.py` | Strokes the skeletons and writes the three woff2 files. |
| `Trace-Light.woff2`, `Trace-Regular.woff2`, `Trace-Bold.woff2` | Built fonts (weights 300, 400, 700). |
| `specimen.html` | Proof page. Open it in a browser from this folder. |
| `../../src/fonts.css` | `@font-face` rules and the metric-matched "Trace Fallback" face. |

## Rebuild

From the repo root, with Python 3.10 or later. Keep the venv outside the repo:

```sh
python3 -m venv /tmp/trace-venv
/tmp/trace-venv/bin/pip install fonttools==4.66.1 skia-pathops==0.9.2 brotli==1.2.0
/tmp/trace-venv/bin/python packages/ui/fonts/trace/build.py
```

The build writes the three woff2 files next to `build.py` and refreshes the glyph grids in
`specimen.html`. It writes the same bytes on every run. Other options:

- `build.py --check` validates `glyphs.json` and writes nothing.
- `build.py --ttf DIR` also writes TTF files into `DIR` (keep them out of the repo).

After a change, open `specimen.html` and check every row at 14 px and
at 128 px in all three weights.

## Construction rules

- Grid: 1 unit = 100 font units (UPM 1000). Cap height 7, x-height 5, ascender 7.5, descender 2.
  Half units are allowed where a shape needs them.
- Strokes run only at 0, 45 or 90 degrees. `build.py` rejects any other segment.
- Bowls are octagons with 1-unit chamfers. There are no curves. Where a bowl meets a stem, the
  corner is square.
- One round pen: round caps, round joins. A polyline with one point is a dot.
- Stroke widths: Light 0.55, Regular 0.8, Bold 1.15 units. Sidebearings grow by 0.3 of the stroke
  change per side, so spacing stays even. Marks above a letter move up by the stroke change, so
  the gap to the letter stays the same.
- Most letter bodies are 3 to 6 units wide. Single stems (i, l, I) are narrower and a few wide
  letters (Ш, Щ, m, æ, œ) are wider. Round letters may be 0.5 unit wider than straight letters.
- Figures are tabular by default (advance 5.8). `zero` gives a slashed zero, `pnum` gives a
  narrower 1. A colon between two figures moves up to the figure center (`calt`), and `case`
  does the same for all-caps text.
- Vertical metrics: ascent 950, descent 250, no line gap (line height 1.2). Caps are centered in
  the line box.
- Tracking is a CSS task: +0.02em at display sizes, +0.06em for all-caps labels. Never negative.

## glyphs.json format

Each glyph has:

- `u`: Unicode code points in hex. One glyph can carry more than one code point.
- `adv`: advance width in units at the Regular stroke.
- `lsb`: the drawing moves right by this many units.
- `p`: polylines, each a list of `[x, y]` points. A closed shape repeats its first point.
- `base` and `marks`: a composite. The build draws the base, then each mark at `[x, y]`.

Mark drawings (`"mark": "above"` and similar) are parts only and do not go into the font.
`kerning` holds glyph classes and pairs in units. `features` holds short feature-file rules.
