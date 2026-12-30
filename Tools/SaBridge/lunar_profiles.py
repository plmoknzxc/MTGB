"""Frozen card identities and bridge evidence for batch 202."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::lunar_tests::lunar_resolution"
DIGEST = "4c025371c284a044fa764a34c0fe1ce8920f675e14d6dc54c49588bf84dfaa29"


@lru_cache(None)
def cases():
    return _read("lunar_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck lunar fixtures before admission")
    entries = {}
    keys = set()
    last = 12679
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 14153 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("trigger", "active", "spell", "static")):
            raise ValueError("Invalid lunar fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 1339:
        raise ValueError("Incomplete lunar fixtures")
    return entries

