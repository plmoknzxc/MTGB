"""Reproducible grouped SA diagnostics. Only report admissions from a verified delta."""
import argparse
import csv
import hashlib
import json
import re
from collections import Counter
from pathlib import Path

from review_queue import load, partition, verify_passed


def read_rows(path):
    with path.open(encoding="utf-8-sig", newline="") as f:
        return list(csv.DictReader(f))


def write_rows(path, rows):
    if not rows:
        raise ValueError("No rows for " + str(path))
    with path.open("w", encoding="utf-8-sig", newline="") as f:
        writer = csv.DictWriter(f, list(rows[0]))
        writer.writeheader()
        writer.writerows(rows)


def select(reviews, scripts, blocked, minimum):
    """Repeated field identities are for triage only. No inferred effects."""
    pending = {r["name"]: r for r in reviews if r["name"] not in blocked}
    single = {n: tuple(r["missing"][0]) for n, r in pending.items()
              if r["status"] == "missing_parts" and len(r["missing"]) == 1}
    counts = Counter(single.values())
    for name, key in single.items():
        if counts[key] >= minimum:
            yield name, "共享字段", " ".join(key)
    for name, row in pending.items():
        if row["status"] in ("similar_structure", "known_parts"):
            text = scripts[name][0].partition("Oracle:")[2].lower()
            if "scry" in text and "draft" not in text:
                yield name, "其他占卜", ""


def prepare(base, number, engine, minimum):
    from catalog import load_sources
    import mechanic_plan
    previous = base / f"batch{number-1}"
    wave = base / f"wave{number}"
    inventory = previous / "cards.jsonl"
    if hashlib.sha256(inventory.read_bytes()).hexdigest() != load(previous / "plan.json")["inventory_sha256"]:
        raise ValueError("Changed baseline inventory")
    trial = load(previous / "trial.json")
    rev, scripts, _, _, _, zh = load_sources(engine)
    if rev != trial["engine"]:
        raise ValueError("Different engine revision")
    cards = {c["name"]: c for c in map(json.loads, inventory.read_bytes().splitlines())}
    blocked = {r["英文名"] for r in read_rows(previous / f"第{number-1}批待专项验证.csv")}
    folder = wave / "baseline"
    folder.mkdir(parents=True, exist_ok=True)
    mechanic_plan.build(cards.values(), scripts, trial["checks"], {}, folder)
    reviews = map(json.loads, (folder / "candidate-review.jsonl").read_bytes().splitlines())
    rows = []
    for name, group, field in select(reviews, scripts, blocked, minimum):
        card = cards[name]
        keys = sorted(k for k, v in card["prints"].items() if v == "outside_batch")
        if card["status"] != "candidate" or not keys:
            raise ValueError("Not a candidate: " + name)
        rows.append(dict(编号=str(len(rows)), 中文名=zh[name], 英文名=name,
                         脚本指纹=card["script_sha256"], 候选印刷标识="; ".join(keys),
                         分组=group, 匹配字段=field))
    path = wave / "input.csv"
    if path.exists() and rows != read_rows(path):
        raise ValueError("Refusing to replace an existing cohort")
    if not path.exists():
        write_rows(path, rows)
    proposals = {}
    for row in rows:
        name = row["英文名"]
        paths = suggest_paths(scripts[name][0])
        if paths:
            proposals[name] = [row["脚本指纹"], paths]
    # Deliberately separate from the reviewed manifests loaded by scenarios171.
    (folder / "suggested-paths.json").write_text(json.dumps(
        dict(diagnostic_only=True, engine=rev, proposals=proposals),
        indent=2, ensure_ascii=False, sort_keys=True), encoding="utf8")
    print(len(proposals), "diagnostic proposals")
    print(Counter(row["分组"] for row in rows))


def resume(base, number):
    """Keep the previous row IDs and reject edits, losses or extra candidates."""
    prev = base / f"batch{number-1}"
    old = read_rows(base / f"wave{number-1}" / "input.csv")
    done = read_rows(prev / f"第{number-1}批逐牌核验.csv")
    todo = read_rows(prev / f"第{number-1}批分组剩余.csv")
    original = {r["英文名"]: r for r in old}
    names = [r["英文名"] for r in done + todo]
    if len(original) != len(old) or len(names) != len(set(names)) or set(names) != original.keys():
        raise ValueError("Previous wave is not a partition")
    for r in done + todo:
        if not original[r["英文名"]].items() <= r.items():
            raise ValueError("Changed card identity: " + r["英文名"])
    rows = [original[r["英文名"]] for r in todo]
    path = base / f"wave{number}" / "input.csv"
    if path.exists():
        if rows != read_rows(path):
            raise ValueError("Different resumed cohort")
    else:
        path.parent.mkdir(parents=True, exist_ok=True)
        write_rows(path, rows)
    print(len(rows), "pending")


def suggest_paths(script):
    """Suggest a test fixture from the printed event, independently of the engine."""
    from scry_paths import spell_path
    from variant_paths import propose
    from transition_paths import propose as transitions
    paths = propose(script) or transitions(script)
    if paths:
        return paths
    direct = spell_path(script)
    if direct:
        return [direct]
    if script.count("\nT:") != 1 or any(t in script for t in ("\nR:", "\nS:")):
        return
    simple = {"Flying", "Flash", "Hexproof", "Defender", "Reach", "Haste", "Lifelink"}
    if any(s[2:] not in simple for s in script.splitlines() if s.startswith("K:")):
        return
    text = re.sub(r" \([^()]*\)", "", script.partition("Oracle:")[2].strip())
    rules = [line for line in text.split(r"\n") if line not in simple]
    if "\nA:" in script:
        # Only an independent tap ability; no filtering, limits or additional costs.
        if len(rules) != 2 or script.count("\nA:") != 1:
            return
        entry = re.fullmatch(r"When this (land|artifact|creature) enters, scry ([12])\.", rules[0])
        mana = {"{T}: Add one mana of any color.": "WUBRG", "{T}: Add {C}.": "C"}.get(rules[1])
        if entry and mana and "\nA:AB$ Mana | Cost$ T | Produced$ " in script:
            event = "land" if entry[1] == "land" else "e"
            return [f"{event}:s:scry{entry[2]}", f"mana:s:{mana}"]
        return
    if not re.search(r"\nTypes:(?:Artifact )?Creature ", script):
        return
    if len(rules) != 1:
        return
    damage = re.fullmatch(r"Whenever you cast your second spell each turn, this creature deals ([1-9]) damage to target opponent\. Scry ([12])\.", rules[0])
    if damage:
        return [f"twice:b:loseB{damage[1]},scry{damage[2]}"]
    match = re.fullmatch(r"([^,]+), (.*?)[sS]cry ([12])\.", rules[0])
    if not match:
        return
    events = {
        "Whenever this creature becomes tapped": ("attack:s",),
        "Whenever this creature attacks": ("attack:s",),
        "Whenever this creature deals combat damage to a player": ("hit:s",),
        "When this creature enters": ("e:s",),
        "Whenever an artifact you control enters": ("art:s",),
        "At the beginning of your upkeep": ("upkeep:s",),
        "Whenever a creature you control dies": ("dead:s", "d:s"),
        "Whenever this creature or another creature you control dies": ("dead:s", "d:s"),
        "Heroic — Whenever you cast a spell that targets this creature": ("targeted:s",),
        "Whenever you cast a spell that targets this creature": ("targeted:s",),
        "Whenever you cast an instant or sorcery spell": ("instant:s",),
        "Whenever you cast a noncreature spell": ("artspell:s",),
        "Flurry — Whenever you cast your second spell each turn": ("twice:s",),
    }
    event = events.get(match[1])
    prefix = {
        "": "",
        "you gain 1 life and ": "life1,",
        "you gain 2 life and ": "life2,",
        "each opponent loses 1 life and you gain 1 life. ": "loseB1,life1,",
        "draw a card, then ": "draw1,",
        "each opponent mills two cards. Then you ": "millB2,",
        "put a +1/+1 counter on this creature, then ": "add1,",
        "put a +1/+1 counter on this creature. ": "add1,",
        "this creature gets +1/+0 until end of turn, then ": "p1/0,",
    }.get(match[2] or "")
    if event and prefix is not None:
        return [f"{ev}:{prefix}scry{match[3]}" for ev in event]


def report(base, number):
    prev, out, wave = base / f"batch{number-1}", base / f"batch{number}", base / f"wave{number}"
    previous = load(prev / "trial.json")
    trial = load(out / "trial.json")
    rows = read_rows(wave / "input.csv")
    old = ["优先队列", "交互复查", "待专项验证"]
    legacy = {kind: read_rows(prev / f"第{number-1}批{kind}.csv") for kind in old}
    prior = {r["英文名"] for r in legacy["待专项验证"]}
    if prior & {r["英文名"] for r in rows}:
        raise ValueError("Overlap with outstanding cohort")
    passed, _, _ = partition(rows, [], previous, trial)
    if previous["engine"] != trial["engine"]:
        raise ValueError("Engine changed")
    hashes = {r["英文名"]: r["脚本指纹"] for r in rows}
    actions, zones = [load(wave / f"{kind}.json") for kind in ("actions", "zones")]
    for proof in actions, zones:
        if (proof["scripts"] != hashes or proof["engine"] != trial["engine"]
                or proof["actions"].keys() != hashes.keys()
                or proof["probe_sha256"] != actions["probe_sha256"]):
            raise ValueError("Probe does not match cohort")
    for row in rows + passed:
        name = row["英文名"]
        slots = actions["actions"][name] | zones["actions"][name]
        row["基础施放或下地"] = slots["cast"]
        row["需复核的基础动作"] = " ".join(k for k, v in slots.items() if v != "resolved")
    delta = verify_passed(base, number, passed, trial)
    accepted = {r["英文名"] for r in passed}
    remaining = [r for r in rows if r["英文名"] not in accepted]
    for row in remaining:
        row["引擎"] = "Forge"
        row["下一步"] = "复查基础操作" if row["需复核的基础动作"] else "补充效果及交互验证"
    write_rows(out / f"第{number}批逐牌核验.csv", passed)
    if remaining:
        write_rows(out / f"第{number}批分组剩余.csv", remaining)
    # Keep the older cohort independent, including its original row IDs and exceptions.
    for kind in old:
        write_rows(out / f"第{number}批{kind}.csv", legacy[kind])
    print(len(passed), len(delta), len(remaining), Counter(r["分组"] for r in passed))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("batch", type=int)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--resume", action="store_true", help="Only continue the previous grouped remainder")
    mode.add_argument("--prepare", type=Path, metavar="PINNED_ENGINE")
    parser.add_argument("--minimum", type=int, default=5)
    args = parser.parse_args()
    root = Path(__file__).resolve().parents[2] / ".tools/sa-plan"
    if args.resume:
        resume(root, args.batch)
    elif args.prepare:
        prepare(root, args.batch, args.prepare, args.minimum)
    else:
        report(root, args.batch)
