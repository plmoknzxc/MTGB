"""Report potential co-occurrence separately from independently checked outcomes."""
from collections import Counter, defaultdict
import csv
import itertools
import json
import re

from card_data import HERE, STREAM


# Conservative families for discovery. A tag observed on a participant is
# not itself proof that the corresponding ability was used in this scenario.
RULES = {
    "伤害": r"\b(?:DealDamage|DamageAll|DamageEach|Fight)\b",
    "抓牌": r"\bDraw\b", "牺牲": r"\b(?:Sac|Sacrifice|SacrificeAll)\b",
    "衍生物": r"\b(?:Token|TokenCopy|CopyPermanent)\b",
    "复制": r"CopySpellAbility|CopyPermanent|Clone|CopySpell",
    "改变目标": r"ChangeTargets|NewTargets",
    "反击": r"\bCounter\b", "放逐": r"\bExile\b",
    "消灭": r"\b(?:Destroy|DestroyAll)\b",
    "攻防修正": r"\b(?:Pump|PumpAll|AddPower|AddToughness|SetPower|SetToughness)\b",
    "指示物": r"PutCounter|RemoveCounter|etbCounter",
    "区域移动": r"ChangeZone|ChangesZone", "入场": r"Destination\$ Battlefield|EntersBattlefield",
    "离场": r"Origin\$ Battlefield", "坟墓场": r"\bGraveyard\b",
    "获得生命": r"\bGainLife\b", "失去生命": r"\bLoseLife\b",
    "选择牌手": r"ValidTgts\$ [^|\n]*(?:Player|Opponent|Any\b)",
    "选择物件": r"ValidTgts\$ [^|\n]*(?:Creature|Permanent|Card|Artifact|Land|Enchantment)",
    "控制权": r"GainControl|ControlExchange|ChangeController",
    "法术力": r"\bMana\b|ProduceMana", "费用修正": r"ReduceCost|RaiseCost|SetCost",
    "触发": r"^T:", "起动": r"^A:AB\$", "替代": r"^R:", "静止": r"^S:",
    "瞬间": r"^Types:.*\bInstant\b", "法术": r"^Types:.*\bSorcery\b",
    "生物": r"^Types:.*\bCreature\b", "地": r"^Types:.*\bLand\b",
    "神器": r"^Types:.*\bArtifact\b", "结界": r"^Types:.*\bEnchantment\b",
}
KEYWORDS = ("Flying", "Reach", "First Strike", "Double Strike", "Trample", "Deathtouch",
            "Lifelink", "Wither", "Vigilance", "Haste", "Shadow", "Indestructible",
            "Skulk", "Horsemanship", "Hexproof", "Shroud", "Flash", "Equip",
            "Menace", "Suspend", "Protection", "Prowess", "Changeling")
PATTERNS = {k: re.compile(v, re.M) for k, v in RULES.items()}
DISPLAY = re.compile(r"\b(?:\w*Description|\w*Prompt|\w*Message|\w*Reminder|\w*Desc)\$[^|\n]*")


def labels(script):
    # Exclude reminder text, localized names, and secondary faces.
    code = DISPLAY.sub("", "\n".join(line for line in script.splitlines()
                                    if not line.startswith(("Name:", "Oracle:", "ManaCost:", "#"))))
    types = {k for k, pattern in PATTERNS.items() if pattern.search(code)}
    types.update(line.split(":")[1] for line in code.splitlines()
                 if line.startswith("K:") and line.split(":")[1] in KEYWORDS)
    return sorted(types or {"其他"})


def matrix(tags, results):
    # Count a label pair once per completed two-size board. Never create an
    # interaction between two keywords solely because they share one card.
    roles = defaultdict(set)
    paired = Counter()
    attempted = Counter()
    links = Counter()
    first = {}
    for (key, size), duel in results.items():
        if size != 2:
            continue
        spec = duel["spec"]
        four = results[(key, 4)]
        if four["spec"] != spec:
            raise ValueError("different spec in the multiplayer test")
        names = set(spec["cards"] + spec["extras"])
        attempted.update(names)
        if duel["status"] != "pass" or four["status"] != "pass":
            continue
        paired.update(names)
        for n in names:
            roles[n].add(spec["family"])
        pairs = {tuple(sorted((left, right)))
                 for a, b in itertools.combinations(names, 2)
                 for left in tags[a] for right in tags[b]}
        links.update(pairs)
        for pair in pairs:
            first.setdefault(pair, key)
    return roles, paired, attempted, links, first


def focuses(results):
    # A label can come from a helper, a tax or a discarded alternative.
    # Only credit the card selected/revealed or actually cast by that board.
    groups = {"insight": Counter(), "arena": Counter()}
    for (key, size), row in results.items():
        if size == 2 and row["family"] in groups and (
                row["status"] == results[key, 4]["status"] == "pass"):
            groups[row["family"]][row["spec"]["cards"][0]] += 1
    return groups


def report(out, scripts, translations, results):
    deck_names = {r["name"] for r in json.loads((STREAM/"DeckEditorRules.json").read_bytes())["cards"]}
    special = {r["name"]: r["kind"] for r in
               map(json.loads, (HERE/"variants/special.jsonl").read_bytes().splitlines())}
    printings = (STREAM/"SaRuntime/printings.tsv").read_bytes().splitlines()[1:]
    ordinary = {line.decode().split("\t")[1] for line in printings}
    if ordinary != scripts.keys() or not ordinary <= deck_names:
        raise ValueError("lab script names differ from the installed ordinary pool")
    tags = {n: labels(s) for n, s in scripts.items()}
    roles, paired, attempted, links, first = matrix(tags, results)
    focus = focuses(results)
    counts = Counter(k for values in tags.values() for k in values)
    with (out/"cards.csv").open("x", encoding="utf-8-sig", newline="") as f:
        w = csv.writer(f)
        w.writerow(["牌名", "中文名", "范围", "正面脚本标签", "参与局面", "双桌通过", "实测组",
                    "揭示选入手牌双桌通过", "永久物施放双桌通过"])
        for name in sorted(deck_names):
            scope = "常规" if name in scripts else special.get(name, "贴纸")
            w.writerow([name, translations.get(name, ""), scope, " | ".join(tags.get(name, [])),
                        attempted[name], paired[name], " | ".join(sorted(roles[name])),
                        focus["insight"][name], focus["arena"][name]])
    with (out/"matrix.csv").open("x", encoding="utf-8-sig", newline="") as f:
        w = csv.writer(f)
        w.writerow(["标签甲", "标签乙", "含甲牌名数", "含乙牌名数", "双桌通过局面同现次数", "示例键"])
        for pair in itertools.combinations_with_replacement(sorted(counts), 2):
            a, b = pair
            w.writerow([a, b, counts[a], counts[b], links[pair], first.get(pair, "")])
    return dict(deckNames=len(deck_names), ordinary=len(scripts), outsideOrdinary=len(deck_names-ordinary),
                tags=len(counts), cooccurringTagPairs=len(links), participatingNames=len(attempted),
                focusedNames={k:len(v) for k,v in focus.items()},
                pairedNames=len(paired), pairedBoards=sum(
                    row["status"] == results[key, 4]["status"] == "pass"
                    for (key, size), row in results.items() if size == 2))
