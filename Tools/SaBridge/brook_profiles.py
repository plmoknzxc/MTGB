"""Frozen card identities and bridge evidence for batch 195."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::brook_tests::brook_resolution"
DIGEST = "79c3128df8df411aca700ef3093c13d4ee4d102ea87d31098af48bb8baa55ccc"


@lru_cache(None)
def cases():
    return _read("brook_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck brook fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (row["seq"] != 6500 + len(entries) or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("arrival", "trigger", "active", "spell", "static")):
            raise ValueError("Invalid brook fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    if len(entries) != 500:
        raise ValueError("Incomplete brook fixtures")
    return entries

