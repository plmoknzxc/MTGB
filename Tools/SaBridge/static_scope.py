"""Shared printed expectations for continuous effects, bound to reviewed SA scripts."""
import csv
import hashlib
from pathlib import Path

with Path(__file__).with_name("scope_cases.tsv").open(encoding="utf8") as stream:
    CASES = {row["name"]: row for row in csv.DictReader(stream, delimiter="\t")}


def profile(script):
    if "\nS:Mode$ Continuous" not in script:
        return
    name = script.partition("\n")[0].removeprefix("Name:")
    row = CASES.get(name)
    if not row or row["sha256"] != hashlib.sha256(script.encode()).hexdigest():
        return
    lines = script.strip().splitlines()
    creature = "Creature" in lines[2][6:].split()
    return dict(kind="StaticScope", creature=creature, trigger="", lines=lines[1:3] + [line for line in lines if line.startswith("PT:")],
                scope=row["side"], selector=row["selector"], effect=row["effect"],
                change=[int(row["power"]), int(row["toughness"])])
