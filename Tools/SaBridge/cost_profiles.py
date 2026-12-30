"""Spell cost fixtures. Each probe specifies the printed, own and opposing costs."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

CASE = "wire::cost_tests::spell_costs"
DIGEST = "f13777660fba09275fb43f63bcc5335092cdd96c4ea6a312cdf623015cc1aa73"


@lru_cache(None)
def cases():
    text = Path(__file__).with_name("cost_cases.jsonl").read_text(encoding="utf8")
    if hashlib.sha256(text.encode()).hexdigest() != DIGEST:
        raise ValueError("Recheck spell cost fixtures")
    entries = {}
    keys = set()
    for seq, line in enumerate(text.splitlines(), 4500):
        row = json.loads(line)
        name = row["name"]
        probes = row["probes"]
        if (name in entries or row["key"] in keys or row["lane"] != "spell_cost"
                or row["seq"] != seq or row["fixture"]["players"][0]["hand"] != [name]
                or not any(own != base or other != base for _, base, own, other in probes)):
            raise ValueError("Invalid cost fixture " + name)
        entries[name] = row
        keys.add(row["key"])
    return entries
