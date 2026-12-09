"""Export existing expedition deck lists for use without a running Forge host."""
import json
from pathlib import Path
import re
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "ThirdParty/Forge/RogueCommander"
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


with ZipFile(SOURCE / "upstream.zip") as archive:
    def read(name):
        return archive.read(name).decode("utf-8-sig")

    translations = json.loads((SOURCE / "i18n/zh.json").read_text(encoding="utf-8-sig"))
    def translated(value):
        return translations.get(value, value)

    traits = []
    rule_cards = {
        read(name).splitlines()[0].removeprefix("Name:"): name.rsplit("/", 1)[-1]
        for name in archive.namelist()
        if name.startswith("res/rogue/cards/") and name.endswith(".txt")
    }
    types = ("ChestEffect", "EventEffect", "AetherEffect", "WoundEffect", "WrathfulEffect",
             "CursedEffect", "NPCEffect", "CustomRunModification")
    for effect_type in types:
        java = next(name for name in archive.namelist() if name.endswith("/" + effect_type + ".java"))
        effects = re.split(r'^    (?=[A-Z][A-Z_0-9]*\(")', read(java), flags=re.M)[1:]
        for effect in effects:
            label = re.match(r'^([A-Z][A-Z_0-9]*)\("([^"]+)",\s*"([^"]+)"', effect)
            if not label:
                continue
            key, identifier, title = label.groups()
            card = next((name for name in re.findall(r'"([^"\n]+)"', effect)
                         if name in rule_cards or name + " 1" in rule_cards), "")
            in_battle = "addEffectCardToCommandZone" in effect or "addCardToCommandZone" in effect
            trait = dict(key=key, id=identifier, title=translated(title), card=card, battle=in_battle,
                         group=effect_type, singleUse="run.consumeEffect(getId())" in effect)
            if effect_type == "ChestEffect" and card in rule_cards:
                script = read("res/rogue/cards/" + rule_cards[card])
                oracle = next(line[7:] for line in script.splitlines() if line.startswith("Oracle:"))
                trait["rules"] = oracle.replace(r"\n", "\n")
                trait["rulesZh"] = translated(oracle).replace(r"\n", "\n")
            if effect_type == "AetherEffect":
                rank = re.search(r'new EffectRankContext\(\s*new int\[\]\{([\d, ]+)\}[^\n]*\n\s*new int\[\]\{([\d, ]+)\}[^\n]*\n\s*\d+,\s*(\d+)\)', effect)
                if rank:
                    trait["costs"] = [int(value) for value in rank.group(1).split(",")]
                    trait["values"] = [int(value) for value in rank.group(2).split(",")]
                    trait["level"] = int(rank.group(3))
            traits.append(trait)
    search_metadata = {}
    with (ROOT / "Assets/StreamingAssets/CardSearch.jsonl").open(encoding="utf-8-sig") as source:
        for line in source:
            card = json.loads(line)
            search_metadata.setdefault(card["name"].casefold(), card)

    commanders = []
    planes = []
    for path in sorted(archive.namelist()):
        if path.startswith("res/rogue/commanders/") and path.endswith(".meta"):
            metadata = properties(read(path))
            base = path[:-5]
            starter = deck(read(base + ".dck"))
            rewards = deck(read(base + "_rewards.dck")) if base + "_rewards.dck" in archive.namelist() else {}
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
                id=Path(base).name, name=commander, description=translated(metadata.get("description", "")),
                theme=translated(metadata.get("theme", "")), unlock=metadata.get("unlock", ""),
                experimental=metadata.get("experimental") == "true", lands=metadata.get("landEdition", ""),
                deck=starter, basicLands=list(dict.fromkeys(basic_lands)), rewards=reward_cards))
        if path.startswith("res/rogue/planebounds/") and path.endswith(".dck"):
            content = read(path)
            metadata = properties(content.split("[Commander]", 1)[0])
            planes.append(dict(id=Path(path).stem, name=metadata["name"], plane=metadata["planeName"],
                               rank=int(metadata.get("type", "0")), deck=deck(content)))
type_lists = (ROOT / "ForgeRuntime/assets/res/lists/TypeLists.txt").read_text(encoding="utf-8-sig")
creature_section = type_lists.split("[CreatureTypes]", 1)[1].split("[", 1)[0]
creature_types = [line.partition(":")[0].strip() for line in creature_section.splitlines() if line.strip()]
used_names = {card["name"] for preset in commanders for card in preset["rewards"]}
for entry in commanders + planes:
    used_names.update(card["name"] for section in entry["deck"]["sections"] for card in section["cards"])
aliases = []
for path in sorted((ROOT / "ForgeRuntime/assets/res/editions").glob("*.txt")):
    text = path.read_text(encoding="utf-8-sig")
    if '"flavorName"' not in text:
        continue
    edition = properties(text)["Code"]
    for match in re.finditer(r'^([^\s]+) [A-Z] (.+?) @.*?\$({[^\n]+})\s*$', text, re.M):
        collector, name, extra = match.groups()
        alias = json.loads(extra).get("flavorName")
        if alias in used_names:
            aliases.append(dict(alias=alias, name=name, edition=edition, collector=collector))
TARGET.write_text(json.dumps(dict(commanders=commanders, planes=planes, traits=traits, creatureTypes=creature_types, ruleCards=[dict(name=name, file=file) for name, file in sorted(rule_cards.items())], aliases=aliases), ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")

