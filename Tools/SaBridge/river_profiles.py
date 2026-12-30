"""Frozen card identities and bridge evidence for batch 196."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::river_tests::river_resolution"
DIGEST = "a1b58c6381b010ad3c0a4d871824257151aa709be65ddfc2955f55f9c1b2fa9f"


@lru_cache(None)
def cases():
    return _read("river_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck river fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (row["seq"] != 7000 + len(entries) or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("arrival", "trigger", "active", "spell", "static")):
            raise ValueError("Invalid river fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    if len(entries) != 500:
        raise ValueError("Incomplete river fixtures")
    return entries

