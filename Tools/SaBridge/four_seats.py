"""Select multiplayer-sensitive scripts, preserving each batch's original identity."""
import json
import re

GROUPS = {
    "control": r"OppCtrl|OppOwn|GainControl|TargetedController|ChangeController|ControlExchange|ExchangeControl|ControlGain|LoseControl|EachCtrl",
    "global": r"(?:SP|AB|DB)\$\s*\w+All\b|\ball (?:non\w+ )?(?:creatures|lands|artifacts|planeswalkers|permanents|enchantments)\b",
    "attack": r"Mode\$ Attacks\b|attack[s]? (?:a |an |each )?(?:planeswalker|battle)|MustBeBlockedByAll",

    "all": r"\beach (?:other )?(?:player|opponent)\b|\ball (?:players|opponents)\b|\bDefined\$ (?:Opponent|Player)\b",
    "target": r"\b(?:any target|any number of target|target (?:player|opponent))\b|ValidTgts\$ [^|\n]*(?:Player|Opponent|Any\b)",
    "combat": r"defendingplayer|defending player|attackedplayer|attackingplayer|\b(?:goad\w*|myriad|melee|dethrone|undaunted|provok\w*)\b",
    "politics": r"\b(?:votes?|voting|council's dilemma|will of the council|tempting offer|join forces|monarch|initiative|friend or foe|lieutenant|assist)\b",
    "scope": r"opponent|player|youdontctrl|nonactivator|noncontroller|each other|commander|team[\w.]*|APNAP|nextalive",
}
PATTERNS = {k: re.compile(v, re.I) for k, v in GROUPS.items()}


def select(script):
    return [k for k, p in PATTERNS.items() if p.search(script)]


def prepare(sa, out, env, scripts, active, active_batch=None):
    """Use the actual catalog, including foundational cards outside approved_keywords."""
    active_batch = set(active_batch or ())
    plan = {}
    for name in sorted(active):
        tags = select(scripts[name])
        if not tags and name in active_batch:
            tags = ["batch"]
        if tags:
            plan[name] = {"name": name, "tags": tags}
            script = scripts[name]
            if "control" in tags and "TargetType$ Spell" in script and re.search(r"^Types:.*\bInstant\b", script, re.M):
                # An artifact creature is also legal for creature-only counters.
                plan[name]["stack_subject"] = ("Memnite" if re.search(
                    r"ValidTgts\$ (?:Card\.)?(?:Creature|Artifact)\b", script) else "Shock")
    for path in sorted(sa.glob("*_cases.jsonl")):
        with path.open(encoding="utf8") as f:
            for line in f:
                r = json.loads(line)
                row = plan.get(r["name"])
                if row is None or not isinstance(r.get("fixture"), dict):
                    continue
                ps = r.get("play_fixture", r["fixture"]).get("players", []) if path.stem in ("terra_cases", "mosaic_cases", "eclipse_cases", "alchemy_cases", "merge_cases", "aligned_cases", "table_cases", "host_cases") else r["fixture"].get("players", [])
                if len(ps) == 2 and ps[0].get("hand", [])[:1] == [r["name"]]:
                    row.update(fixture=r.get("play_fixture", r["fixture"]), source=path.stem)
                    if path.stem in ("terra_cases", "mosaic_cases", "eclipse_cases", "alchemy_cases", "merge_cases", "aligned_cases", "table_cases", "host_cases"):
                        if r.get("setup") in ("attack", "blocked"):
                            row["terra_setup"] = r["setup"]
                        for key in ("turns_taken", "terra_setup"):
                            if key in r:
                                row[key] = r[key]
                    if r.get("mesa_setup"):
                        row.pop("stack_subject", None)
                        row["mesa_setup"] = r["mesa_setup"]
                    for key in ("tap_foe", "pre_aura"):
                        if r.get(key):
                            row[key] = True
                    if row["name"] not in active_batch:
                        continue
                    if r.get("setup") in ("shock", "response"):
                        row["stack_subject"] = "Shock" if r["setup"] == "shock" else "Runeclaw Bear"
                        if "play_fixture" in r or path.stem in ("terra_cases", "mosaic_cases", "eclipse_cases", "alchemy_cases", "merge_cases", "aligned_cases", "table_cases", "host_cases"):
                            row["stack_subject"] = row["fixture"]["players"][1]["hand"][0]
                    elif r.get("setup") == "combat":
                        row["combat"] = True
    path = out / "four-seat-plan.jsonl"
    with path.open("w", encoding="utf8", newline="\n") as f:
        for row in plan.values():
            f.write(json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n")
    report = out / "four-seat-report.jsonl"
    env.update(MTGB_SA_FOUR_PLAN=str(path.resolve()), MTGB_SA_FOUR_REPORT=str(report.resolve()))
    # A failed test run must never be able to reuse an old receipt.
    report.unlink(missing_ok=True)
    return plan


def verify(out, plan):
    """Do not credit these probes as single-card effect proofs."""
    seen = set()
    failed = set()
    targeted = branches = after_exit = 0
    report = out / "four-seat-report.jsonl"
    with report.open(encoding="utf8") as f:
        for line in f:
            row = json.loads(line)
            name = row["name"]
            if name not in plan or name in seen:
                raise ValueError("Duplicate or unexpected four-seat result: " + name)
            seen.add(name)
            # Bits 0..3 identify the original seats. Seat 1 leaves in the
            # second pass, where seats 2..4 keep their IDs.
            seats = row.get("targets")
            remaining = row.get("after_exit")
            if (any(k in row for k in ("menu_error", "pending", "panic"))
                    or row.get("steps", -1) < 0 or row.get("ticks", 0) < 1
                    or type(seats) is not int or not 0 <= seats <= 15
                    or type(remaining) is not int or not 0 <= remaining <= 14
                    or remaining & 1 or (not seats & 1 and remaining)
                    or row.get("menu") != seats):
                failed.add(name)
            elif seats:
                targeted += 1
                branches += seats.bit_count()
                after_exit += remaining.bit_count()
    if failed or seen != set(plan):
        raise ValueError(f"Four-seat verification: {len(plan)-len(seen)} missing, "
                         f"{len(failed)} failed. See {report}: "
                         f"{sorted(failed | (set(plan)-seen))[:10]}")
    print("Four-seat play probes:", len(seen), "player-target menus:", targeted,
          "target branches:", branches, "after departure:", after_exit)
