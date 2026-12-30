"""Single library searches. Every profile pins the full source and its independent fixture."""
import csv
import hashlib
from pathlib import Path

with Path(__file__).with_suffix(".tsv").open(encoding="utf8") as f:
    CASES = {r["name"]: r for r in csv.DictReader(f, delimiter="\t")}


def profile(script):
    name = script.partition("\n")[0].removeprefix("Name:")
    row = CASES.get(name)
    if not row:
        return
    if hashlib.sha256(script.encode()).hexdigest() != row["sha256"]:
        raise ValueError(f"Recheck search fixture: {name}")
    lines = script.splitlines()
    return dict(kind="Modular", event="search_wave", target=row["filter"],
                trigger=row["text"], cost=row["cost"], keys=[l[2:] for l in lines if l.startswith("K:")],
                creature="Creature" in lines[2].split(":")[1].split(),
                lines=lines[1:4 if lines[3].startswith("PT:") else 3],
                ops=[[row["mode"],int(row["count"]),int(row["optional"])],
                     [row["zone"],int(row["tapped"]),0]])


def normalize(script, spec):
    # SA's DB Optional flag makes finding a card optional, not searching at all.
    # Offer the choice on the entry trigger before searching and shuffling.
    if spec["ops"][0][0] == "entry" and spec["ops"][0][2] and "OptionalDecider$" not in script:
        script = script.replace(" | Execute$ ", " | OptionalDecider$ You | Execute$ ", 1)
        script = script.replace(" | Optional$ True", "")
    # The Scarecrow's "up to two" applies to the count. Once sacrificed,
    # the library is still searched and shuffled even if nothing is found.
    if spec["ops"][0][0] == "activate" and not spec["ops"][0][2]:
        script = script.replace(" | Optional$ True", "")
    if spec["ops"][0][1] == 250:
        script = script.replace("AnyNumber$ True","ChangeNum$ 250").replace("ChangeNum$ 99","ChangeNum$ 250")
    return script
