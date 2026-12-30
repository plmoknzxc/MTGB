"""Replay admitted token, search or flashback profiles and check the Chinese fields of both seat views."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
from unittest.mock import patch

from token_events import CASES as TOKEN_CASES
from search_wave import CASES as SEARCH_CASES
from flashback_spells import CASES as FLASHBACK_CASES


# These exact protocol values are handled by the existing Unity dialog and
# mulligan code. Don't exempt arbitrary prose, even in these same requests.
CONTRACT = {
    # BattlefieldController.CardSelection translates this exact sort mode.
    ("OrderCards", "message", "Choose order of cards to put into the library\nClosest to bottom"),
    ("dialog", "message", "getAbilityToPlay"),
    ("dialog", "message", "ManaColor"),
    ("InputMulligan", "label:keep", "Keep"),
    ("InputMulligan", "label:again", "Mulligan"),
    # BattlefieldController.OptionLabel maps these exact dialog labels.
    ("InputConfirm", "label:yes", "Yes"),
    ("InputConfirm", "label:no", "No"),
}


def leaks(frame, name):
    request = frame.get("request") or {}
    kind = request.get("kind")
    fields = []
    if kind not in ("InputPassPriority", "InputAttack", "InputBlock"):
        for key in ("abilityText", "message"):
            fields.append((kind, key, request.get(key)))
        for option in request.get("options", []):
            fields.append((kind, "label:" + option["id"], option.get("label")))
            ability = option.get("ability")
            if isinstance(ability, dict):
                fields.append((kind, "ability:" + option["id"], ability.get("description")))
    for view in frame["views"]:
        for player in view["players"]:
            for card in player["battlefield"]:
                if card.get("token"):
                    fields.append(("token", "currentRules", card.get("currentRules")))
        for item in view["stackItems"]:
            if item["source"]["name"] == name or item["source"].get("token"):
                fields.append(("stack", "description", item.get("description")))
    return {row for row in fields if row[2] and re.search("[a-zA-Z]{3,}", row[2]) and row not in CONTRACT}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--event", choices=("token_event", "flashback_spell", "search_wave"), default="token_event")
    parser.add_argument("--worker", type=Path)
    parser.add_argument("--trial", type=Path, default=os.environ.get(
        "MTGB_SA_TRIAL", Path(__file__).with_name("approved_keywords.json")))
    parser.add_argument("--report", type=Path)
    parser.add_argument("--additions", type=Path, help="Compare all additions against this previous trial")
    args = parser.parse_args()
    if args.worker:
        os.environ["MTGB_SA_WORKER"] = str(args.worker.resolve(strict=True))
    os.environ["MTGB_SA_TRIAL"] = str(args.trial.resolve(strict=True))
    import land_smoke
    from pipeline_smoke import check

    raw = args.trial.read_bytes()
    trial = json.loads(raw)
    if args.additions:
        baseline = json.loads(args.additions.read_bytes())
        if trial["engine"] != baseline["engine"] or not baseline["cards"].items() <= trial["cards"].items():
            raise ValueError("Mismatched previous trial")
        expected = {k:v for k,v in trial["cards"].items() if k not in baseline["cards"]}
        profiles = {k:trial["checks"][k] for k in expected}
    else:
        profiles = {k: v for k, v in trial["checks"].items() if v.get("event") == args.event}
        expected = {"token_event": TOKEN_CASES, "flashback_spell": FLASHBACK_CASES, "search_wave": SEARCH_CASES}[args.event]
    if not profiles or profiles.keys() != expected.keys():
        raise ValueError(f"Trial and {args.event} fixtures differ: " + str(profiles.keys() ^ expected.keys()))
    counts = {}
    issues = set()

    class AuditedTable(land_smoke.Table):
        def read(self):
            super().read()
            counts[name] += 1
            issues.update((name, *row) for row in leaks(self.frame, name))

    # One profile at a time. Keep this independent of the parallel smoke runner.
    with patch.object(land_smoke, "Table", AuditedTable):
        for name, spec in profiles.items():
            counts[name] = 0
            check(name, spec)
            if not counts[name]:
                raise ValueError("No session for " + name)
    report = dict(worker_sha256=hashlib.sha256(land_smoke.WORKER.read_bytes()).hexdigest(),
                  trial_sha256=hashlib.sha256(raw).hexdigest(), frames=counts, issues=sorted(issues))
    if args.report:
        args.report.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf8")
    print(len(counts), "profiles,", sum(counts.values()), "frames,", len(issues), "suspect strings")
    if issues:
        for row in sorted(issues)[:12]:
            print(row)
        raise SystemExit(1)


if __name__ == "__main__":
    main()
