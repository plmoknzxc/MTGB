"""Frozen card identities and bridge evidence for batch 205."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::aurora_tests::aurora_resolution"
DIGEST = "0068c7d591a1b086a1ffbf29acde3d5c2f95ebd18b42f95527d5cbe99d1bb402"


@lru_cache(None)
def cases():
    return _read("aurora_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck aurora fixtures before admission")
    entries = {}
    keys = set()
    last = 14375
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 14895 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("active","trigger","spell","static")):
            raise ValueError("Invalid aurora fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 519:
        raise ValueError("Incomplete aurora fixtures")
    return entries

