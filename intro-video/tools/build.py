"""Builds index.html from index.template.html by inlining the letter outlines from glyphs.json."""
import json, os

root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
tpl = open(os.path.join(root, "index.template.html"), encoding="utf8").read()
g = json.load(open(os.path.join(root, "glyphs.json"), encoding="utf8"))
clip = "".join(f'<path d="{x["d"]}" />' for x in g["glyphs"])
html = tpl.replace("/*GLYPHS*/", json.dumps(g)).replace("<!--GCLIP-->", clip)
open(os.path.join(root, "index.html"), "w", encoding="utf8").write(html)
print("index.html written,", len(html) // 1024, "KB")
