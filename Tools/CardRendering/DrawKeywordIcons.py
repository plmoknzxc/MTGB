"""Rasterize the battlefield pictograms into the keyword atlas (resvg-py, Pillow)."""
import io
import json
from pathlib import Path

import resvg_py
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[2] / "Assets/Resources/UI/KeywordIcons"
PAPER = "#f6f1df"
INK = "#14141b"
GRANTED = "#23caff"
ICE = "#a6e1e7"


def path(shape, fill=PAPER):
    return f'<path fill="{fill}" fill-rule="evenodd" d="{shape}"/>'


# Monochrome silhouettes in an 80-unit square. Keep room for the ink
# keyline and the outer blue stroke of abilities gained on the battlefield.
MARKS = {
    "SUMMONING_SICKNESS": "M5 32 L44 26 L45 35 L25 62 L49 58 L51 69 L9 75 L8 66 L28 39 L7 43 Z M46 7 H74 V14 L59 31 H75 V39 H47 V32 L62 15 H46 Z",
    "FLYING": "M7 71 Q17 60 18 42 Q19 28 34 24 C50 20 63 16 74 6 Q69 26 47 32 L32 36 Q39 37 63 32 Q56 44 39 47 L27 49 Q32 51 49 50 Q42 60 23 61 L14 72 Z",
    "REACH": "M8 19 Q35 15 49 24 L54 19 L48 14 L74 6 L66 32 L61 26 L56 31 Q65 45 61 72 L52 59 Q55 44 50 37 L25 62 L25 69 L6 74 L11 55 L18 55 L43 30 Q36 25 21 28 Z",
    "TRAMPLE": "M23 5 H54 L50 21 Q52 27 61 33 L65 42 L54 39 L47 44 L35 39 L26 44 L15 41 L11 34 L21 26 Z M14 46 Q22 45 24 51 L10 56 Z M29 46 Q40 42 44 50 L27 56 Z M51 47 Q61 40 73 52 L54 54 Z M4 61 H34 L25 75 L19 67 Z M42 61 H76 L58 68 L52 75 Z",
    "FLASH": "M45 4 L46 26 L68 14 L54 34 L76 36 L52 45 L65 66 L45 53 L35 76 L34 54 L12 66 L26 46 L4 44 L28 35 L15 14 L35 27 Z M40 25 L33 41 L40 55 L47 39 Z",
    "HASTE": "M41 7 L71 6 L44 32 L64 30 L16 75 L31 45 L11 48 Z M8 18 L27 17 L19 27 Z M4 36 L17 32 L10 41 Z",
    "VIGILANCE": "M4 43 Q40 -4 76 43 Q40 86 4 43 Z M14 42 Q24 31 30 31 Q19 46 33 56 Q23 52 14 42 Z M66 42 Q56 31 50 31 Q61 46 47 56 Q57 52 66 42 Z M40 26 L34 42 L40 56 L46 42 Z M31 10 L40 4 L49 10 L40 16 Z",
    "FIRST_STRIKE": "M74 6 L66 27 L36 50 L46 61 L32 58 L27 55 L13 73 L6 66 L24 52 L21 47 L18 33 L29 43 L52 13 Z M8 15 L32 24 L26 30 Z",
    "DOUBLE_STRIKE": "M46 5 L41 20 L25 35 L32 44 L21 41 L10 56 L4 50 L17 38 L14 27 L21 30 L32 12 Z M74 11 L69 30 L42 54 L51 65 L37 61 L25 75 L19 69 L33 57 L29 44 L39 51 L56 16 Z",
    "DEATHTOUCH": "M15 47 Q2 11 40 7 Q78 11 65 47 L64 55 L53 58 L50 71 L45 70 L45 62 L42 64 L42 73 L38 73 L38 64 L35 62 L35 70 L30 71 L27 58 L16 55 Z M20 31 Q17 50 34 45 L36 39 Z M60 31 Q63 50 46 45 L44 39 Z M40 45 L34 56 L46 56 Z",
    "LIFELINK": "M40 73 C32 58 12 52 8 34 C3 15 22 9 33 21 L26 31 C20 23 14 27 18 37 Q21 45 31 51 Q24 40 40 6 Q56 40 49 51 Q59 45 62 37 C66 27 60 23 54 31 L47 21 C58 9 77 15 72 34 C68 52 48 58 40 73 Z M40 28 Q29 49 40 51 Q51 49 40 28 Z",
    "MENACE": "M5 11 Q14 25 34 24 L36 65 Q9 56 5 11 Z M15 31 L19 42 L30 44 L27 36 Z M75 11 Q66 25 46 24 L44 65 Q71 56 75 11 Z M65 31 L61 42 L50 44 L53 36 Z",
    "DEFENDER": "M8 71 L14 56 L14 29 L8 23 L8 10 L19 10 L19 19 L28 19 L28 10 L35 10 L35 19 L45 19 L45 10 L52 10 L52 19 L61 19 L61 10 L72 10 L72 23 L66 29 L66 56 L72 71 L51 71 L51 54 Q51 43 40 39 Q29 43 29 54 L29 71 Z M20 32 L20 46 L24 46 L24 32 Z M60 32 L60 46 L56 46 L56 32 Z",
    "WARD": "M40 5 Q49 16 69 16 Q70 53 40 75 Q10 53 11 16 Q31 16 40 5 Z M40 17 Q32 23 21 24 Q23 46 40 62 Q57 46 59 24 Q48 23 40 17 Z M40 24 L49 38 L40 53 L31 38 Z",
    "HEXPROOF": "M40 6 Q54 17 69 17 L67 30 L57 30 L63 37 L40 56 L49 39 L26 46 L42 20 L20 23 Q22 46 40 62 Q53 52 66 43 Q60 62 40 75 Q9 52 11 17 Q26 17 40 6 Z",
    "INDESTRUCTIBLE": "M5 30 L22 10 L58 10 L75 30 L40 73 Z M18 29 L33 29 L40 57 L47 29 L62 29 L51 21 L29 21 Z",
    "PROTECTION": "M40 5 Q48 15 69 15 Q69 54 40 75 Q11 54 11 15 Q32 15 40 5 Z M39 18 Q30 24 21 24 Q22 44 39 61 Z M46 23 L59 25 Q56 41 46 50 Z",
    "SHROUD": "M6 69 Q15 47 18 29 Q23 10 40 5 Q57 10 62 29 Q65 47 74 69 L54 61 L40 74 L26 61 Z M40 19 Q22 34 25 55 L40 45 L55 55 Q58 34 40 19 Z",
    "SHADOW": "M56 6 C26 20 32 62 71 54 C54 82 9 72 9 40 Q11 8 56 6 Z M58 16 L62 28 L74 32 L62 36 L58 48 L54 36 L42 32 L54 28 Z",
    "FEAR": "M13 24 Q40 -11 67 24 L61 49 L48 71 L32 71 L19 49 Z M21 28 Q23 44 34 39 L33 30 Z M59 28 Q57 44 46 39 L47 30 Z M40 43 Q29 45 36 63 L44 63 Q51 45 40 43 Z",
    "INTIMIDATE": "M4 5 L27 20 L40 14 L53 20 L76 5 L68 41 L53 66 L50 51 L40 74 L30 51 L27 66 L12 41 Z M15 26 L22 42 L35 43 L31 35 Z M65 26 L58 42 L45 43 L49 35 Z",
    "HORSEMANSHIP": "M15 69 L25 58 Q42 46 39 31 L20 44 L8 35 L26 16 L24 5 L38 13 L49 6 L48 15 Q65 25 72 45 L59 39 L69 55 L57 51 L65 69 Z M23 28 L34 19 L33 26 Z",
    "LANDWALK": "M4 52 L21 24 L29 32 L45 9 L76 52 L49 52 L54 41 L45 30 L34 44 L27 39 L17 52 Z M43 38 Q52 49 38 54 Q28 60 66 67 L11 71 Q10 60 31 51 Q42 47 43 38 Z",
    "EXALTED": "M40 4 L52 24 L45 45 L71 33 L64 48 L46 53 L40 76 L34 53 L16 48 L9 33 L35 45 L28 24 Z M40 15 L36 24 L40 33 L44 24 Z",
    "WITHER": "M6 73 L18 53 Q6 23 70 6 L63 23 L45 30 L62 30 L50 47 L34 46 L44 54 L23 59 L14 74 Z M21 49 Q31 29 55 18 Q39 28 21 49 Z",
    "TOXIC": "M40 5 C33 23 12 38 15 54 C21 81 59 81 65 54 C68 38 47 23 40 5 Z M30 35 H50 V42 H46 V49 L55 62 H25 L34 49 V42 H30 Z",
    "ANNIHILATOR": "M40 4 L50 24 L72 15 L61 36 L76 47 L53 50 L46 75 L34 54 L10 63 L21 42 L4 29 L30 27 Z M40 25 L28 39 L40 50 L52 39 Z",
    "COMMANDER": "M5 15 L25 31 L40 5 L55 31 L75 15 L62 55 H18 Z M20 61 H60 V70 H20 Z",
    "TOKEN": "M40 5 L72 23 V57 L40 75 L8 57 V23 Z M40 15 L21 25 L40 35 L59 25 Z M17 33 V52 L36 63 V43 Z M63 33 L44 43 V63 L63 52 Z",
}

COLORS = {"W":"#fff1be", "U":"#77cafa", "B":"#bc9acc", "R":"#f48770", "G":"#87cda0", "C":"#d6dae4"}
SHIELD = "M4 5Q11 6 16 2q6 4 12 3v10q-1 9-12 15Q5 23 4 15z"
INNER = "M8 9q5 0 8-3 4 3 8 3v6q-1 6-8 11-7-5-8-11z"


def shield(kind):
    hexproof = kind.startswith("HEXPROOF_")
    flags = kind.rsplit("_", 1)[-1]
    hues = ([COLORS[x] for x in flags] if all(x in COLORS for x in flags)
            else list(COLORS.values())[:5] if flags in ("ALL","COLOREDSPELLS") else [ICE])
    stripes = "".join(f'<rect x="{7+i*18/len(hues):.2f}" y="5" width="{18/len(hues)+.1:.2f}" height="23" fill="{h}"/>'
                      for i,h in enumerate(hues))
    body = path(SHIELD) + f'<defs><clipPath id="field">{path(INNER)}</clipPath></defs><g clip-path="url(#field)">{stripes}</g>'
    if hexproof:
        return body + path("M20 7l-10 11 6-1-3 7 10-13-6 2z", INK)
    if flags == "ALL":
        return body + path("M16 8l2 5 5 2-5 2-2 6-2-6-5-2 5-2z", INK)
    if flags == "COLOREDSPELLS":
        return body + path("M11 10h8l3 3-3 9H9zm2 3-1 3h6l1-3z", INK)
    return body + path("M16 9l5 6-5 7-5-7z", INK)


def draw(kind, size, granted=False):
    if kind in MARKS:
        drawing = path(MARKS[kind])
    else:
        drawing = f'<g transform="scale(2.5)">{shield(kind)}</g>'
    view = "-7 -7 94 94" if granted else "-1 -1 82 82"
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}">{drawing}</svg>'
    pixels = size * 3
    raw = Image.open(io.BytesIO(resvg_py.svg_to_bytes(svg_string=svg, width=pixels, height=pixels))).convert("RGBA")
    keyline = Image.new("RGBA", raw.size, INK)
    alpha = raw.getchannel("A")
    keyline.putalpha(alpha.filter(ImageFilter.MaxFilter(13)))
    keyline.alpha_composite(raw)
    if granted:
        # Bake the contour into a second cell to keep the same mesh and
        # sampling cost at runtime. The corners remain fully transparent.
        stroke = Image.new("RGBA", raw.size, GRANTED)
        stroke.putalpha(alpha.filter(ImageFilter.MaxFilter(37)))
        stroke.alpha_composite(keyline)
        keyline = stroke
    return keyline.resize((size, size), Image.Resampling.LANCZOS)


if __name__ == "__main__":
    entries = json.loads((ROOT / "Index.json").read_text(encoding="utf-8"))["entries"]
    atlas = Image.new("RGBA", (494 * 2, 740))
    for e in entries:
        kind = e["kind"]
        if kind not in MARKS and not kind.startswith(("HEXPROOF_", "PROTECT_")) and kind != "PROTECTION":
            raise ValueError(f"Missing drawing for {kind}")
        atlas.paste(draw(kind,e["width"]), (e["x"], e["y"]))
        atlas.paste(draw(kind,e["width"],True), (e["x"] + atlas.width // 2, e["y"]))
    atlas.save(ROOT / "ForgeAbilities.png", optimize=True)
