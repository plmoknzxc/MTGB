"""Frozen card identities, effect fixtures and bridge evidence for batch 186."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::wave_tests::wave_resolution"
DIGEST = "c28c9c1dfc2db39f04c6103084dfb6a7f74405b3f2a07cacd080faab70f35a30"


@lru_cache(None)
def cases():
    raw = (HERE / "wave_cases.jsonl").read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != DIGEST:
        raise ValueError("Recheck wave fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("attack", "zone", "cost")):
            raise ValueError("Invalid wave fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    return entries

