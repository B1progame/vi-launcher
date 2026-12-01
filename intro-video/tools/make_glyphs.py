"""Extracts the outlines of the title letters from Segoe UI Black as SVG path data.

Run:  python tools/make_glyphs.py   (writes glyphs.json next to index.html)
The letters are laid out for a 1920x1080 canvas, centred on x=960 with their baseline at y=BASELINE.
"""
import json
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen

FONT = r"C:\Windows\Fonts\seguibl.ttf"
TEXT = "GTAVI"
CAP = 236.0          # cap height in px
BASELINE = 392.0
TRACK = 10.0         # extra space between letters in px
GAP = 56.0          # extra space between GTA and VI in px

font = TTFont(FONT)
gs = font.getGlyphSet()
cmap = font.getBestCmap()
upm = font["head"].unitsPerEm
hb = BoundsPen(gs)
gs[cmap[ord("H")]].draw(hb)
s = CAP / hb.bounds[3]

advances = []
for ch in TEXT:
    advances.append(font["hmtx"][cmap[ord(ch)]][0] * s)
total = sum(advances) + TRACK * (len(TEXT) - 1) + GAP
x = 960.0 - total / 2.0

glyphs = []
bx0 = by0 = 1e9
bx1 = by1 = -1e9
for i, ch in enumerate(TEXT):
    name = cmap[ord(ch)]
    pen = SVGPathPen(gs, ntos=lambda v: f"{v:.1f}")
    tp = TransformPen(pen, (s, 0, 0, -s, x, BASELINE))
    gs[name].draw(tp)
    bp = BoundsPen(gs)
    gs[name].draw(TransformPen(bp, (s, 0, 0, -s, x, BASELINE)))
    b = bp.bounds
    bx0, by0, bx1, by1 = min(bx0, b[0]), min(by0, b[1]), max(bx1, b[2]), max(by1, b[3])
    glyphs.append({"ch": ch, "d": pen.getCommands(), "bbox": [round(v, 1) for v in b]})
    x += advances[i] + TRACK + (GAP if ch == "A" else 0)

out = {"glyphs": glyphs, "bbox": [round(bx0, 1), round(by0, 1), round(bx1, 1), round(by1, 1)]}
json.dump(out, open("glyphs.json", "w"))
print("bbox", out["bbox"], "letters", len(glyphs))
