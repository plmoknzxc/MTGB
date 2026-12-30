"""Write a dated Arena Brawl pool from an MTGJSON AtomicCards.json.xz snapshot."""
from catalog_reference import open_printings
import argparse
import json
import lzma
import unicodedata
from pathlib import Path


def normalized(name):
    return unicodedata.normalize("NFKC", name).replace("’", "'").casefold()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("snapshot", type=Path)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2]
    with lzma.open(args.snapshot, "rt", encoding="utf-8") as source:
        snapshot = json.load(source)

    # Forge uses full names for split cards and front names for adventures and DFCs.
    statuses = {}
    for name, faces in snapshot["data"].items():
        for face in faces:
            if face.get("side", "a") != "a":
                continue
            status = face.get("legalities", {}).get("brawl")
            if status not in ("Legal", "Banned"):
                continue
            for alias in {name, face.get("faceName", name)}:
                key = normalized(alias)
                if key in statuses and statuses[key] != status:
                    raise ValueError(f"Conflicting Brawl status for {alias}")
                statuses[key] = status

    with open_printings() as source:
        names = {json.loads(line)["name"] for line in source}
    def names_for(status):
        matched = sorted(name for name in names if statuses.get(normalized(name)) == status)
        if any(";" in name or "\n" in name for name in matched):
            raise ValueError("Card name cannot be represented in the rules snapshot")
        return matched

    legal, banned = names_for("Legal"), names_for("Banned")
    if len(legal) < 1000 or "Channel" not in banned or "Black Lotus" in legal:
        raise ValueError("Unexpected Arena Brawl data")
    date = snapshot["meta"]["date"]
    path = root / "Assets/StreamingAssets/DeckFormats/Brawl" / (date + ".txt")
    lines = [
        "# Arena Brawl card legality from MTGJSON AtomicCards " + snapshot["meta"]["version"],
        "# https://mtgjson.com/api/v5/AtomicCards.json.xz",
        "[format]", "Name:Brawl", "Type:Casual", "Subtype:Commander", "Effective:" + date,
        "Sets:", "Additional:" + "; ".join(legal), "Banned:" + "; ".join(banned),
    ]
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{date}: {len(legal)} legal, {len(banned)} banned in the local catalog")


if __name__ == "__main__":
    main()
