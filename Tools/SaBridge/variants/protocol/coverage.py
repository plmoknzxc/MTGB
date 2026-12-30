"""Reconcile the main-deck audit with the separately verified auxiliary zones."""
import csv
from collections import Counter
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[4]


def audit(folder):
    data = Path(__file__).resolve().parents[1] / "special.jsonl"
    records = {r["name"]: r for r in map(json.loads, data.read_bytes().splitlines()) if r["kind"] != "Host"}
    keys = {k: r["name"] for r in records.values() for k in r["printings"]}
    if len(records) != 474 or len(keys) != 681:
        raise ValueError("Auxiliary manifest changed")
    cs = (ROOT / "Assets/Scripts/Networking/SaTableSetup.cs").read_text(encoding="utf8")
    sections = dict(Plane=0, Phenomenon=0, Scheme=1, Vanguard=2, Conspiracy=3, Attraction=4, Contraption=5)
    names = set()
    for text in re.findall(r'^\s*("[0-5]\|.+?"),?\s*$', cs, re.M):
        section, name, zh, key, agenda, *extra = json.loads(text).split("|")
        r = records[name]
        if (name in names or zh != r["zh"] or sections[r["kind"]] != int(section)
                or (r["kind"] == "Phenomenon") != (agenda == "P")
                or sorted([key, *extra]) != sorted(r["printings"])):
            raise ValueError("Unity mode index mismatch: " + name)
        names.add(name)
    if names != records.keys():
        raise ValueError("Incomplete Unity mode index")
    with (folder / "remaining.tsv").open(encoding="utf-8-sig") as source:
        rows = list(csv.DictReader(source, delimiter="\t", quoting=csv.QUOTE_NONE))
    remaining = {r["printing"]: r["name"] for r in rows}
    if len(remaining) != len(rows) or not keys.items() <= remaining.items():
        raise ValueError("Missing mode cards or overlap with the main deck")
    other = set(remaining) - keys.keys()
    if other != {f"SUNF/{i}" for i in range(1, 49)}:
        raise ValueError("Check unclassified physical keys: " + repr(sorted(other)[:5]))
    return dict(auxiliary_names=len(names), auxiliary_printings=len(keys),
                by_zone=dict(Counter(r["kind"] for r in records.values())), sticker_sheets=len(other))
