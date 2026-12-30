"""Frozen card identities and bridge evidence for batch 209."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::zenith_tests::alpine_resolution"
DIGEST = "ffaa6d3839c80f1dbd5b50a5a0064fb8c6c16b6cb11b1e312323822160eb101a"


@lru_cache(None)
def cases():
    return _read("alpine_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck alpine fixtures before admission")
    entries = {}
    keys = set()
    last = 21833
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 22923 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("active","trigger","spell","static")):
            raise ValueError("Invalid alpine fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 268:
        raise ValueError("Incomplete alpine fixtures")
    return entries

