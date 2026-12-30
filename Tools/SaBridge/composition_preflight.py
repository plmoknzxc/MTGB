"""List required per-card suites before a full migration run. Never approves cards."""
import argparse
from collections import defaultdict
import json
from pathlib import Path

from migration import missing_mechanic_cases, TARGET_ACTIVATION


def plan(baseline, trial):
    previous = json.loads((baseline / "trial.json").read_bytes())
    if previous["engine"] != trial["engine"]:
        raise ValueError("Different engine revisions")
    for name, digest in previous["cards"].items():
        if trial["cards"].get(name) != digest:
            raise ValueError(f"Changed or missing prior approval: {name}")
    pending = trial["cards"].keys() - previous["cards"].keys()
    required = defaultdict(set)
    with (baseline / "cards.jsonl").open(encoding="utf8") as f:
        for card in map(json.loads, f):
            name = card["name"]
            if name not in pending:
                continue
            if card["script_sha256"] != trial["cards"][name]:
                raise ValueError(f"Stale script for {name}")
            pending.remove(name)
            spec = trial["checks"][name]
            primary = {
                "Modular": TARGET_ACTIVATION,
                "CreatureAura": "catalog_aura::enchant_and_lose_host",
                "StaticScope": ("catalog_conditional_boost::printed_conditions" if spec.get("scope") == "self"
                                else "catalog_anthem::continuous_scope_and_source_removal"),
            }.get(spec["kind"], "catalog_auto::paired_keyword_effects")
            expected = {primary, *spec.get("requires", [])}
            if spec.get("creature", True):
                expected.add("catalog_combat::every_admitted_creature_attacks_and_checks_evasion")
            if spec.get("landFace"):
                from spell_land import LAND_CASE
                expected.add(LAND_CASE)
            # Predict follow-up obligations without altering the inventory.
            # The primary suite is a plan, not an observed test result.
            for gap in missing_mechanic_cases([dict(card, status="active", cases=expected.copy())]):
                if "case" in gap:
                    expected.add(gap["case"])
                else:
                    choices = gap["require_one_of"]
                    expected.add(" OR ".join(choices) or "NO TEST: " + ", ".join(gap["features"]))
            for case in expected:
                required[case].add(name)
    if pending:
        raise ValueError(f"Unknown new names: {sorted(pending)}")
    return {case: sorted(names) for case, names in sorted(required.items())}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path, help="previous batch folder")
    parser.add_argument("trial", type=Path, help="candidate trial.json")
    parser.add_argument("--json", action="store_true", help="include names for each planned test")
    args = parser.parse_args()
    cases = plan(args.baseline, json.loads(args.trial.read_bytes()))
    if args.json:
        print(json.dumps(cases, ensure_ascii=False, indent=2))
    else:
        for case, names in cases.items():
            print(len(names), case)
