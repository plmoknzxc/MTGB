# Keyword icons

The artwork in `ForgeAbilities.png` is drawn for MTGB's battlefield.
Summoning sickness uses its own mark below the name band, outside the keyword row.
`Index.json` maps keyword identifiers to 80 × 80 cells using top-left coordinates.
The 988 × 740 atlas contains two 494 × 740 panels. The left panel holds regular
icons. The right panel repeats the same cells with a blue contour for granted
abilities. Protection and hexproof variants retain the relevant mana colors.
Flash stays available in the atlas for other views. The battlefield filters it
before measuring the icon row or counting overflow.

Rebuild the atlas with `python Tools/CardRendering/DrawKeywordIcons.py` using
Pillow and resvg-py. The drawing source defines the silhouettes and their ink outlines.
