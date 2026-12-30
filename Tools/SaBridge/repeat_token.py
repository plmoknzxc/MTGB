"""Independently pin both scripts for reusable token generators."""
import csv
import hashlib
from pathlib import Path

with Path(__file__).with_suffix(".tsv").open(encoding="utf8") as f:
    CASES = {row["name"]: row for row in csv.DictReader(f, delimiter="\t")}


def profile(script):
    if "\nA:AB$ Token | Cost$ " not in script:
        return
    from modular import localized
    lines = script.strip().splitlines()
    name = lines[0].removeprefix("Name:")
    case = CASES.get(name)
    if not case or hashlib.sha256(script.encode()).hexdigest() != case["card_sha256"]:
        return
    assert f"TokenScript$ {case['key']} |" in lines[-2]
    cost = lines[-2].split("Cost$ ")[1].split(" |")[0]
    rule = localized()[name].split("：", 1)[1].split(" (")[0]
    creature = "Creature" in lines[2].split(":")[1].split()
    return dict(kind="Modular", event="repeat_token", target=case["key"], cost=cost,
                ops=[["Token", 1, 0]], trigger=rule, keys=[], creature=creature,
                lines=lines[1:4 if creature else 3])


def generator(name, tokens, check):
    from catalog import TOKEN_COLORS
    case = CASES[name]
    key = case["key"]
    token = tokens[key].strip()
    if hashlib.sha256(token.encode()).hexdigest() != case["token_sha256"]:
        raise ValueError("Revalidate token " + key)
    colors = TOKEN_COLORS[token.splitlines()[2].removeprefix("Colors:")][0]
    keywords = "、".join({"Flying": "飞行", "Changeling": "化形"}[line[2:]]
                        for line in token.splitlines() if line.startswith("K:"))
    return key, token, case["label"], colors, keywords, check["trigger"]
