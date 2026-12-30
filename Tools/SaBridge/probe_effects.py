"""Offline effect witnesses for candidate cards. This cannot change eligibility."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import subprocess

from catalog import load_sources
from migration import digest, encode
from probe_batch import BASIC, inventory

KEYWORDS = {k.lower(): k for k in (
    "Flying", "Reach", "Haste", "Vigilance", "Defender", "Trample", "Menace",
    "Indestructible", "Deathtouch", "First Strike", "Double Strike", "Lifelink")}


def printed_keywords(oracle):
    # Parse lists of printed abilities, never a conditional grant in a sentence.
    found = set()
    for line in oracle.split("\\n"):
        parts = re.split(r"[,;]\s+", re.sub(r"\([^()]*\)", "", line.lower()).strip())
        # Avoid picking up fragments like "If X, flying, ...".
        if parts[0].strip() in KEYWORDS or all(
                part.strip() in KEYWORDS or re.fullmatch(
                    r"[a-z-]+(?: \{[^}]+\}| \d+)?|(?:protection|hexproof) from [a-z -]+", part.strip())
                for part in parts):
            found.update(KEYWORDS[p.strip()] for p in parts if p.strip() in KEYWORDS)
    return found


def abilities(lines):
    """Expected totals come from the printed sentence, not SA's DB/AB parameters."""
    rules = next((l[7:] for l in lines if l.startswith("Oracle:")), "").split("\\n")
    for rule in rules:
        entry = rule.startswith("When this creature enters, ")
        if entry:
            mana = lines[1].removeprefix("ManaCost:")
            if not re.fullmatch(r"(?:[1-9]|[WUBRG])(?: [WUBRG])*", mana):
                continue
            symbols = mana.split()
            text = rule.split(", ", 1)[1]
            indexes = [i for i, l in enumerate(lines) if l.startswith("T:Mode$ ChangesZone | ")
                       and "Destination$ Battlefield | ValidCard$ Card.Self | " in l
                       and l.endswith("TriggerDescription$ " + rule)]
        else:
            cost, _, text = rule.partition(": ")
            if not re.fullmatch(r"(?:\{[1-9WUBRG]\})+(?:, \{T\})?|\{T\}", cost):
                continue
            symbols = re.findall(r"\{(.)\}", cost)
            indexes = [i for i, l in enumerate(lines) if l.startswith("A:AB$ ")]
        delta = [0, 0, 0, 0]
        text = text.lower()
        if m := re.fullmatch(r"draw (a card|two cards|three cards)\.", text):
            effect = "Draw"
            delta[1] = ("a card", "two cards", "three cards").index(m[1]) + 1
        elif m := re.fullmatch(r"you gain ([1-9]) life\.", text):
            effect = "GainLife"
            delta[0] = int(m[1])
        elif not entry and (m := re.fullmatch(r"this creature gets ([+-]\d)/([+-]\d) until end of turn\.", text)):
            effect = "Pump"
            delta[2:] = [int(m[1]), int(m[2])]
            if not any(delta):
                continue
        else:
            continue
        lands = []
        for item in symbols:
            if item != "T":
                lands.extend(["Forest"] * int(item) if item.isdigit() else [BASIC[item]])
        if delta[1] and ("As long as you have one or fewer cards in hand, if you would draw one or more "
                         "cards, you draw that many cards plus one instead.") in rules:
            delta[1] += 1
        yield ("Entry" if entry else "Activate") + effect, indexes, dict(
            entry=entry, tap="T" in symbols, lands=lands, delta=delta)


def plan(cards, scripts):
    cases, held = {}, {}
    for c in cards:
        if c["status"] != "candidate":
            continue
        name = c["name"]
        script, = scripts[name]
        if digest(script.encode()) != c["script_sha256"]:
            raise ValueError(f"Stale inventory: {name}")
        lines = script.splitlines()
        if "ALTERNATE" in lines or not any(re.fullmatch(r"PT:\d+/[1-9]\d*", l) for l in lines):
            continue
        if not any(l.startswith("Types:") and "Creature" in l[6:].split() for l in lines):
            continue
        oracle = next((l[7:] for l in lines if l.startswith("Oracle:")), "")
        printed = printed_keywords(oracle)
        marked = defaultdict(list)
        for i, line in enumerate(lines):
            if line.startswith("K:") and line[2:] in KEYWORDS.values():
                marked[line[2:]].append(i)
        for effect in sorted(printed | marked.keys()):
            key = name, effect
            if key in cases or key in held:
                raise ValueError(f"Repeated scenario: {key}")
            if effect not in printed or len(marked[effect]) != 1:
                held[key] = "review_text_or_script"
                continue
            hits = 2 if "Double Strike" in printed else 1
            factor = 1
            if effect == "Trample":
                if ("If this creature would deal combat damage to a player, it deals double that damage "
                        "to that player instead.") in oracle.split("\\n"):
                    factor = 2
            if effect == "Lifelink" and "If you would gain life, you gain twice that much life instead." in oracle.split("\\n"):
                factor = 2
            cases[key] = dict(name=name, script=script, effect=effect, remove=marked[effect][0],
                              hits=hits, factor=factor)
        for effect, indexes, ability in abilities(lines):
            key = name, effect
            if len(indexes) != 1 or key in cases or key in held:
                cases.pop(key, None)
                held[key] = "review_ability_mapping"
                continue
            cases[key] = dict(name=name, script=script, effect=effect, remove=indexes[0], ability=ability)
    return cases, held


def reconcile(cases, results):
    seen = {}
    for row in results:
        key = row["name"], row["effect"]
        if key in seen or key not in cases:
            raise ValueError(f"Unexpected result: {key}")
        seen[key] = row["result"]
    if not cases or seen.keys() != cases.keys():
        raise ValueError("Missing effect results")
    return seen


def remaining(script, witnessed):
    # Queue top-level abilities only. An SVar can be shared across effects.
    # Retain original feature list in the report for the full subtree audit.
    lines = script.splitlines()
    helpers = {}
    for line in lines:
        if m := re.match(r"SVar:(\w+):DB\$ (\w+)", line):
            helpers[m[1]] = m[2]
    for i, line in enumerate(lines):
        if i in witnessed or not line or line.startswith((
                "Name:", "Types:", "PT:", "Oracle:", "ManaCost:", "Colors:", "SVar:", "#")):
            continue
        if line.startswith("K:"):
            yield "K:" + line[2:].partition(":")[0]
        elif m := re.match(r"([ATSR]):(\w+)\$ (\w+)", line):
            tag = ":".join(m.groups())
            if m[1] == "T":
                for field in ("Origin", "Destination", "Execute"):
                    if value := re.search(r"\| " + field + r"\$ (\w+)", line):
                        tag += "/" + (helpers.get(value[1], "other") if field == "Execute" else value[1])
            yield tag
        else:
            yield "review:" + line.partition(":")[0]


def report(folder, cards, rev, scripts, cases, checked, held):
    folder.mkdir(parents=True, exist_ok=True)
    totals = defaultdict(Counter)
    rows = defaultdict(dict)
    for (name, effect), status in sorted((checked | held).items()):
        totals[effect][status] += 1
        rows[name][effect] = status
    names = 0
    queue, single = Counter(), Counter()
    with (folder / "effects.jsonl").open("w", encoding="utf8") as out:
        for c in cards:
            if c["status"] != "candidate":
                continue
            effects = rows.get(c["name"], {})
            names += "paired" in effects.values()
            witnessed = {cases[c["name"], key]["remove"] for key, status in effects.items() if status == "paired"}
            pending = list(remaining(scripts[c["name"]][0], witnessed))
            if witnessed:
                queue.update(set(pending))
                if len(pending) == 1:
                    single.update(pending)
            out.write(encode(dict(name=c["name"], zh=c["zh"], script_sha256=c["script_sha256"],
                                  features=c["features"], effects=effects, remaining_heads=pending)) + "\n")
    with (folder / "queue.tsv").open("w", encoding="utf8") as out:
        out.write("family\tonly_remaining_head\tnames_with_witness\n")
        for key in sorted(queue, key=lambda k: (-single[k], -queue[k], k)):
            out.write(f"{key}\t{single[key]}\t{queue[key]}\n")
    with (folder / "groups.tsv").open("w", encoding="utf8") as out:
        out.write("effect\tresult\tcount\n")
        for key, counts in sorted(totals.items()):
            for result, n in counts.most_common():
                out.write(f"{key}\t{result}\t{n}\n")
    summary = encode(dict(engine=rev, attempted=len(checked), paired=Counter(checked.values())["paired"],
                          matched_names=len(rows), names_with_witness=names, precheck_held=len(held),
                          outcomes=Counter(checked.values()), by_effect=totals))
    (folder / "summary.json").write_text(summary + "\n", encoding="utf8")
    print(summary)
    if "panic" in checked.values():
        raise SystemExit("SA panicked, inspect effects.jsonl")


def controls():
    # Synthetic cards are kept out of the coverage report. Require mismatched
    # effect values to fail, even when SA successfully loads and resolves them.
    examples = {k: f"K:{k}\nOracle:{k}" for k in KEYWORDS.values()}
    for action, phrase, field in (("Draw", "draw a card.", "NumCards"),
                                  ("GainLife", "you gain 1 life.", "LifeAmount")):
        text = "When this creature enters, " + phrase
        examples["Entry" + action] = (
            "T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | "
            f"Execute$ Trig | TriggerDescription$ {text}\nSVar:Trig:DB$ {action} | Defined$ You | {field}$ 1\n"
            f"Oracle:{text}")
        examples["Activate" + action] = (
            f"A:AB$ {action} | Cost$ T | Defined$ You | {field}$ 1 | SpellDescription$ {phrase.capitalize()}\n"
            f"Oracle:{{T}}: {phrase.capitalize()}")
    examples["ActivatePump"] = (
        "A:AB$ Pump | Cost$ G | Defined$ Self | NumAtt$ +1 | SpellDescription$ "
        "This creature gets +1/+0 until end of turn.\nOracle:{G}: This creature gets +1/+0 until end of turn.")
    for effect, body in examples.items():
        name = "Scenario " + effect
        script = f"Name:{name}\nManaCost:1 G\nTypes:Creature Bear\nPT:3/3\n{body}"
        jobs, held = plan([dict(status="candidate", name=name, script_sha256=digest(script.encode()))],
                          {name: [script]})
        if held or set(jobs) != {(name, effect)}:
            raise ValueError(f"Invalid control: {name}")
        case = jobs[name, effect]
        yield case, "paired"
        if "ability" in case:
            wrong = re.sub(r"((?:NumAtt|NumCards|LifeAmount)\$ \+?)1", r"\g<1>2", script)
            yield dict(case, script=wrong), ("original/modified_stats" if effect == "ActivatePump"
                                            else "original/life_or_draw")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("root", "baseline", "exe", "out"):
        parser.add_argument("--" + arg, type=Path, required=True)
    args = parser.parse_args()
    rev, scripts, tokens, *_ = load_sources(args.root)
    cards = inventory(args.baseline, rev)
    cases, held = plan(cards, scripts)
    checks = list(controls())
    check = subprocess.run([args.exe], input=encode([[row for row, _ in checks], {}]).encode(),
                           stdout=subprocess.PIPE, check=True, timeout=60)
    actual = list(map(json.loads, check.stdout.decode().splitlines()))
    expected = [dict(name=row["name"], effect=row["effect"], result=result) for row, result in checks]
    if actual != expected:
        raise ValueError(f"Effect probe failed its controls: {actual}")
    run = subprocess.run([args.exe], input=encode([list(cases.values()), tokens]).encode(),
                         stdout=subprocess.PIPE, timeout=300, check=True)
    results = reconcile(cases, map(json.loads, run.stdout.decode().splitlines()))
    report(args.out, cards, rev, scripts, cases, results, held)


if __name__ == "__main__":
    main()
