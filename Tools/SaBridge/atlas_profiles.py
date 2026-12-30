"""Exact printing and rules-face identities for the first nonstandard layout batch."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

CASE = "wire::zenith_tests::atlas_resolution"
DIGEST = "299495fafa8b767d8a132134472b8c4ad41711462901b47c998bac55ee37d1e0"

@lru_cache(None)
def cases():
    data = Path(__file__).with_name("atlas_cases.jsonl").read_text(encoding="utf8")
    if hashlib.sha256(data.encode()).hexdigest() != DIGEST:
        raise ValueError("Review changed Atlas cases")
    result = {}
    seen = set()
    for seq, line in enumerate(data.splitlines(), 32685):
        row = json.loads(line)
        name = row["name"]
        if (row["seq"] != seq or name in result or row["fixture"]["players"][0]["hand"][0] != name
                or row["category"] not in ("adventure", "saga") or row["lane"] != "trigger"
                or row["part"] != row["lane"] or row["key"] not in row["printings"]
                or seen.intersection(row["printings"]) or row["faces"][0] != name
                or len(row["faces"]) != (2 if row["category"] == "adventure" else 1)):
            raise ValueError("Invalid Atlas case " + name)
        seen.update(row["printings"])
        result[name] = row
    if not result:
        raise ValueError("Empty Atlas batch")
    return result

def reviewed(card):
    row = cases().get(card["name"])
    return bool(row and row["script_sha256"] == card["script_sha256"]
                and card.get("probe") == "loaded" and card.get("zh")
                and all(card["prints"].get(key) == "other_layout" for key in row["printings"]))

def layout(name, key):
    row = cases()[name]
    if key not in row["printings"]:
        raise ValueError(f"Unreviewed printing {key} for {name}")
    # These Omen promos have reversible art, with the same two spells in
    # the same order as the regular printing. Still require the pinned key.
    if row.get("omen") and key in {"TDM/378", "TDM/379", "TDM/381"}:
        return "reversible_card"
    return row["category"]

def verify_printing(name, record):
    layout(name, record["key"])
    row = cases()[name]
    expected = "Omen" if row.get("omen") else "Adventure" if row["category"] == "adventure" else "None"
    if (record["ambiguous"] or record["name"] != name
            or record["splitType"] != expected
            or [f["name"] for f in record["faces"]] != cases()[name]["faces"]):
        raise ValueError("Review Atlas face identity " + record["key"])

# The reverse illustrations have their own deck identifiers. Their rules
# still have both Omen faces, in the same order as the reviewed front.
OMEN_REVERSES = {
    "TDM/378☇": "Marang River Regent",
    "TDM/379☇": "Scavenger Regent",
    "TDM/381☇": "Bloomvine Regent",
}


def admit_omen_reverses(catalog, index, search):
    wanted = set(OMEN_REVERSES) | {key[:-1] for key in OMEN_REVERSES}
    records = {}
    if search.intersection(OMEN_REVERSES) or not index.keys().isdisjoint(OMEN_REVERSES):
        raise ValueError("Changed Omen promo coverage")
    with catalog.open(encoding="utf-8-sig") as stream:
        for line in stream:
            row = json.loads(line)
            key = row["key"]
            if key in wanted:
                if key in records:
                    raise ValueError("Duplicate Omen promo " + key)
                records[key] = row
    if records.keys() != wanted:
        raise ValueError("Missing Omen promo")
    for key, name in OMEN_REVERSES.items():
        front, reverse = records[key[:-1]], records[key]
        verify_omen_pair(key, name, index, front, reverse)
    index.update(OMEN_REVERSES)


def verify_omen_pair(key, name, index, front, reverse):
    if (OMEN_REVERSES.get(key) != name or index.get(key[:-1]) != name
            or not front or front["key"] != key[:-1] or not reverse or reverse["key"] != key
            or reverse["ambiguous"] or reverse["name"] != name
            or reverse["splitType"] != "Omen" or reverse["faces"] != front["faces"]
            or reverse["deckLimit"] != front["deckLimit"]):
        raise ValueError("Review Omen reverse art " + key)
    verify_printing(name, front)


def rules(name, localized):
    return r"\n".join(localized[f] for f in cases()[name]["faces"] if localized.get(f))

def cast_labels(name, script, zh, localized):
    """Keep the two text boxes separate even when one face has no abilities."""
    front, side = cases()[name]["faces"]
    costs = [line[9:] for line in script.splitlines() if line.startswith("ManaCost:")]
    if len(costs) != 2 or [line[5:] for line in script.splitlines() if line.startswith("Name:")] != [front, side]:
        raise ValueError("Changed alternate spell " + name)
    def title(n, price):
        if price == "no cost":
            return "使用地牌 · " + zh[n]
        return zh[n] + " " + "".join("{" + symbol + "}" for symbol in price.split())
    kind = "预兆" if "\nAlternateMode:Omen\n" in script else "历险"
    return {"FrontSpell": title(front, costs[0]), "SideSpell": kind + " · " + title(side, costs[1]),
            "FrontRules": localized.get(front, "").replace("\\n", "\n"),
            "SideRules": localized[side].replace("\\n", "\n")}


# Keep the upstream hash in the catalog. Only lower the exact reviewed scripts
# to SA operations. Separate phased objects from the later destruction list,
# and remember the first fighter before announcing the second target.
CORRECTIONS = {'Arni Slays the Troll': [('NumAtt$ +0 | SubAbility$ DBFight',
                           'NumAtt$ +0 | RememberTargets$ True | SubAbility$ DBFight'),
                          ('DBFight:DB$ Fight |', 'DBFight:DB$ Fight | Defined$ Remembered |'),
                          ('TargetMax$ 1\nSVar:DBMana',
                           'TargetMax$ 1 | SubAbility$ DBClear\n'
                           'SVar:DBClear:DB$ Cleanup | ClearRemembered$ True\n'
                           'SVar:DBMana')],
 'The Curse of Fenric': [('TargetMin$ 0 | TargetsForEachPlayer$ True',
                          'TargetMin$ 0 | TargetMax$ 4 | TargetsForEachPlayer$ True'),
                         ('Chap3:DB$ Fight |', 'Chap3:DB$ Pump | NumAtt$ +0 | RememberTargets$ True |'),
                         ('Chap3Fight:DB$ Fight | Defined$ Targeted',
                          'Chap3Fight:DB$ Fight | Defined$ Remembered')],
 'The Day of the Doctor': [('RevealedLibraryPosition$ -1',
                            'RevealedLibraryPosition$ -1 | RevealRandomOrder$ True'),
                           (' | ConditionCheckSVar$ Y | ConditionSVarCompare$ GE1', '')],
 'The Phasing of Zhalfir': [('RememberAffected$ True', 'ImprintCards$ Targeted'),
                            ('TrigIn:DB$ Phases | Defined$ Remembered',
                             'TrigIn:DB$ Phases | Defined$ Imprinted'),
                            ('DBCleanup:DB$ Cleanup | ClearRemembered$ True',
                             'DBCleanup:DB$ Cleanup | ClearImprinted$ True')],
 'Virtue of Knowledge': [('ValidTgts$ Activated.YouCtrl,Triggered.YouCtrl | TgtZone$ Stack',
                          'ValidTgts$ Card | TargetType$ Activated.YouCtrl,Triggered.YouCtrl')]}

def runtime(name, script):
    if name not in CORRECTIONS:
        return script
    row = cases()[name]
    if hashlib.sha256(script.encode()).hexdigest() != row["script_sha256"]:
        raise ValueError("Changed upstream script for " + name)
    for source, replacement in CORRECTIONS[name]:
        if script.count(source) != 1:
            raise ValueError("Changed SA operation in " + name)
        script = script.replace(source, replacement)
    return script
