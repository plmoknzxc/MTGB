"""Frozen card identities and bridge evidence for batch 200."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::orbit_tests::orbit_resolution"
DIGEST = "6e1eab0e97da93531956d8216db84b7537c176d3cd70ddc5d4e9b9e2761c2f77"


@lru_cache(None)
def cases():
    return _read("orbit_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck orbit fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (row["seq"] != 11198 + len(entries) or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("trigger", "active", "spell", "static")):
            raise ValueError("Invalid orbit fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    if len(entries) != 843:
        raise ValueError("Incomplete orbit fixtures")
    return entries

