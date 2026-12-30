"""Validate or stage reviewed construction facts without a running rules engine.

The shared file includes non-obvious partners, companion masks and identity
exceptions. Do not infer those from translated rules or the first printed face.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import tempfile

from catalog_reference import DATA, printing_lines

RULES = DATA.parent / "DeckEditorRules.json"
COMPANIONS = (
    "Gyruda, Doom of Depths", "Jegantha, the Wellspring", "Kaheera, the Orphanguard",
    "Keruga, the Macrosage", "Lurrus of the Dream-Den", "Lutri, the Spellchaser",
    "Obosh, the Preypiercer", "Umori, the Collector", "Yorion, Sky Nomad", "Zirda, the Dawnwaker",
)


def validate(data, names, catalog_hash):
    if not names or data["catalogHash"] != catalog_hash:
        raise ValueError("Wrong printing catalog")
    if tuple(data["companions"]) != COMPANIONS or not names.issuperset(COMPANIONS):
        raise ValueError("Companion order defines the bit mask")
    cards = {row["name"]: row for row in data["cards"]}
    if len(cards) != len(data["cards"]) or cards.keys() != names:
        raise ValueError("Missing, duplicate or unexpected card name")
    for name, row in cards.items():
        for key, limit in (("identity", 32), ("companions", 1 << len(COMPANIONS)), ("types", 1 << 31)):
            if type(row[key]) is not int or not 0 <= row[key] < limit:
                raise ValueError(f"{name}: invalid {key}")
        if any(type(row[key]) is not bool for key in ("commander", "brawl", "land")):
            raise ValueError(f"{name}: expected boolean eligibility flags")
        for key in ("partners", "exemptions"):
            references = row.get(key, [])
            if (not isinstance(references, list) or len(set(references)) != len(references)
                    or not names.issuperset(references)):
                raise ValueError(f"{name}: unknown or duplicate {key}")
        for partner in row.get("partners", ()):
            if name not in cards[partner].get("partners", ()):
                raise ValueError(f"{name}: asymmetric pairing with {partner}")
    return cards


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument("--check", action="store_true", help="verify the bundled rules and digest")
    action.add_argument("--reviewed", type=Path, help="JSON with reviewed rules for this catalog")
    parser.add_argument("--output", type=Path, help="staged output outside the live data directory")
    args = parser.parse_args()
    if bool(args.reviewed) != bool(args.output):
        parser.error("--reviewed and --output must be used together")
    info = json.loads((DATA / "data.json").read_bytes())
    raw = (args.reviewed or RULES).read_bytes()
    data = json.loads(raw)
    names = {json.loads(line)["name"] for line in printing_lines()}
    cards = validate(data, names, info["catalogHash"])
    if args.check:
        if hashlib.sha256(raw).hexdigest() != info["deckRulesHash"]:
            raise ValueError("Bundled deck rules do not match the manifest")
    else:
        output = args.output.resolve()
        if (output.is_relative_to(DATA.parent.resolve()) or output == args.reviewed.resolve()
                or output.suffix != ".json"):
            parser.error("Use a separate staging JSON file outside StreamingAssets")
        raw = json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
        output.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=output.parent) as folder:
            staged = Path(folder) / output.name
            staged.write_bytes(raw)
            os.replace(staged, output)
    print(f"Verified {len(cards)} names, {len(COMPANIONS)} companions, SHA256 {hashlib.sha256(raw).hexdigest()}")


if __name__ == "__main__":
    main()
