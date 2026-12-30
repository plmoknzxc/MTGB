"""Rebuild or compare expedition data using only the checked-in data files."""
import argparse
import json
from pathlib import Path
import re

from catalog_reference import construction, editions

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "ThirdParty/CardData/Expedition"
TARGET = ROOT / "Assets/StreamingAssets/expedition-catalog.json"


def properties(text):
    return dict(line.split("=", 1) for line in text.splitlines()
                if "=" in line and not line.lstrip().startswith("#"))


def deck(text):
    sections = {}
    current = None
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("[") and line.endswith("]"):
            current = line[1:-1]
        elif match := re.fullmatch(r"(\d+)\s+([^|]+)(?:\|([^|]+))?(?:\|([^|]+))?.*", line):
            if current is None or current.lower() == "metadata":
                continue
            count, name, edition, printing = match.groups()
            card = dict(name=name, count=int(count))
            if edition:
                card["edition"] = edition
            if printing and printing.startswith("["):
                card["collector"] = printing.strip("[]")
            elif printing and printing.isdecimal():
                card["art"] = int(printing)
            sections.setdefault(current, []).append(card)
    return dict(sections=[dict(name=name, cards=cards) for name, cards in sections.items()])


def build():
    translations = json.loads((SOURCE / "zh.json").read_bytes())
    rule_cards = json.loads((SOURCE / "rules.json").read_bytes())
    traits = json.loads((SOURCE / "traits.json").read_bytes())

    def translated(value):
        return translations.get(value, value)

    for trait in traits:
        trait["title"] = translated(trait["title"])
        if trait["group"] == "ChestEffect" and trait["card"] in rule_cards:
            oracle = rule_cards[trait["card"]]["rules"]
            trait["rules"] = oracle.replace(r"\n", "\n")
            trait["rulesZh"] = translated(oracle).replace(r"\n", "\n")

    search_metadata = {}
    with (ROOT / "Assets/StreamingAssets/CardSearch.jsonl").open(encoding="utf-8-sig") as source:
        for line in source:
            card = json.loads(line)
            search_metadata.setdefault(card["name"].casefold(), card)

    commanders = []
    planes = []
    for path in sorted((SOURCE / "commanders").glob("*.properties")):
        metadata = properties(path.read_text(encoding="utf-8-sig"))
        starter = deck(path.with_suffix(".dck").read_text(encoding="utf-8-sig"))
        reward_path = path.with_name(path.stem + "_rewards.dck")
        rewards = deck(reward_path.read_text(encoding="utf-8-sig")) if reward_path.exists() else {}
        command_zone = next(s["cards"] for s in starter["sections"] if s["name"] == "Commander")
        commander = command_zone[0]["name"]
        basics = ("Plains", "Island", "Swamp", "Mountain", "Forest")
        basic_lands = []
        for entry in command_zone:
            identity = search_metadata.get(entry["name"].casefold(), {}).get("identity")
            if identity is not None:
                basic_lands.extend(land for i, land in enumerate(basics) if identity & (1 << i))
            else:
                basic_lands.extend(c["name"] for section in starter["sections"] if section["name"] == "Main"
                                   for c in section["cards"] if c["name"] in basics)
        if not basic_lands or metadata.get("includeColorlessBasics") == "true":
            basic_lands.append("Wastes")
        reward_cards = [c for s in rewards.get("sections", []) for c in s["cards"]]
        for reward in reward_cards:
            rarity = search_metadata.get(reward["name"].casefold(), {}).get("rarity", "")
            if rarity:
                reward["rarity"] = rarity
        commanders.append(dict(
            id=path.stem, name=commander, description=translated(metadata.get("description", "")),
            theme=translated(metadata.get("theme", "")), unlock=metadata.get("unlock", ""),
            experimental=metadata.get("experimental") == "true", lands=metadata.get("landEdition", ""),
            deck=starter, basicLands=list(dict.fromkeys(basic_lands)), rewards=reward_cards))
    for path in sorted((SOURCE / "planebounds").glob("*.dck")):
        content = path.read_text(encoding="utf-8-sig")
        metadata = properties(content.split("[Commander]", 1)[0])
        planes.append(dict(id=path.stem, name=metadata["name"], plane=metadata["planeName"],
                           rank=int(metadata.get("type", "0")), deck=deck(content)))
    with construction() as archive:
        type_lists = archive.read("lists/TypeLists.txt").decode("utf-8-sig")
    creature_section = type_lists.split("[CreatureTypes]", 1)[1].split("[", 1)[0]
    creature_types = [line.partition(":")[0].strip() for line in creature_section.splitlines() if line.strip()]
    used_names = {card["name"] for preset in commanders for card in preset["rewards"]}
    for entry in commanders + planes:
        used_names.update(card["name"] for section in entry["deck"]["sections"] for card in section["cards"])
    aliases = []
    for text in editions():
        if '"flavorName"' not in text:
            continue
        edition = properties(text)["Code"]
        for match in re.finditer(r'^([^\s]+) [A-Z] (.+?) @.*?\$({[^\n]+})\s*$', text, re.M):
            collector, name, extra = match.groups()
            alias = json.loads(extra).get("flavorName")
            if alias in used_names:
                aliases.append(dict(alias=alias, name=name, edition=edition, collector=collector))
    return dict(commanders=commanders, planes=planes, traits=traits, creatureTypes=creature_types,
                ruleCards=[dict(name=name, file=entry["file"]) for name, entry in sorted(rule_cards.items())],
                aliases=aliases)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    data = build()
    result = json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n"
    if args.check:
        if TARGET.read_text(encoding="utf-8-sig") != result:
            raise ValueError("Expedition catalog differs from its sources")
    else:
        TARGET.write_text(result, encoding="utf-8")
    print("Expedition:", {key: len(rows) for key, rows in data.items()})
