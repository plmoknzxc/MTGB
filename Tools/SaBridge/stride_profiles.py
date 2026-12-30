"""Frozen card identities and bridge evidence for batch 190."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::stride_tests::stride_resolution"
DIGEST = "1f66388ac9adbbcaccdcbe243d0436684db0bacdfd99120d5e6b73d8389ab84d"


@lru_cache(None)
def cases():
    return _read("stride_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck stride fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("trigger", "tap", "cast", "static")):
            raise ValueError("Invalid stride fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    return entries

