"""Frozen card identities and bridge evidence for batch 198."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::nova_tests::nova_resolution"
DIGEST = "826cabaf06dd9a7ffdcf7a9b0e639e6c1665e6fb2b80103cb9193d86e4e09c35"


@lru_cache(None)
def cases():
    return _read("nova_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck nova fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (row["seq"] != 8950 + len(entries) or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("arrival", "trigger", "active", "spell", "static")):
            raise ValueError("Invalid nova fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    if len(entries) != 1748:
        raise ValueError("Incomplete nova fixtures")
    return entries

