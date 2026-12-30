"""Frozen card identities and bridge evidence for batch 194."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::tide_tests::tide_resolution"
DIGEST = "ad447ed6146c745929d932ef346f1570b83a6a03d0ae9c43842d6c436c3100c6"


@lru_cache(None)
def cases():
    return _read("tide_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck tide fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (row["seq"] != 6000 + len(entries) or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("arrival", "trigger", "active", "spell", "static")):
            raise ValueError("Invalid tide fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    if len(entries) != 500:
        raise ValueError("Incomplete tide fixtures")
    return entries

