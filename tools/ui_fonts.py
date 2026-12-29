"""Rebuild the small UI fallbacks from NotoSansCJK-Regular.ttc 2.004 (fonttools)."""
import json
import sys
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont

src = Path(__file__).resolve().parents[1] / "src"
entries = json.loads((src / "locales.json").read_text(encoding="utf-8"))
# Each language selector has to be readable before any language is chosen.
selector = "日本語 简体中文 繁體中文 한국어"
for face, lang, column in [(0, "JP", 0), (1, "KR", 4), (2, "SC", 2), (3, "TC", 3)]:
    font = TTFont(sys.argv[1], fontNumber=face, recalcTimestamp=False)
    assert font["name"].getDebugName(1) == "Noto Sans CJK " + lang
    texts = [([key] + values)[column] for key, values in entries.items()]
    chars = {ord(c) for c in selector + "".join(texts) if ord(c) >= 0x3000}
    options = subset.Options()
    options.layout_features = []
    options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    builder = subset.Subsetter(options)
    builder.populate(unicodes=chars)
    builder.subset(font)
    # Give the modified fonts their own family and PostScript names.
    family = "Mimi UI " + lang
    ps_name = "MimiUI" + lang
    names = font["name"]
    for name_id, value in [(1, family), (3, ps_name), (4, family), (6, ps_name)]:
        names.setName(value, name_id, 3, 1, 1033)
    cff = font["CFF "].cff
    cff.fontNames[0] = ps_name
    cff.topDictIndex[0].FamilyName = family
    cff.topDictIndex[0].FullName = family
    font.save(src / "fonts" / (lang + ".otf"))
