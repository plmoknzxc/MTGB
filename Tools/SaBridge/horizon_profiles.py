"""Frozen card identities and bridge evidence for batch 207."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::zenith_tests::horizon_resolution"
DIGEST = "8cc5cc6b7f6ce528fd317f062af00e70cd8513908a8d7746f1a0d160ba36d6a9"


@lru_cache(None)
def cases():
    return _read("horizon_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck horizon fixtures before admission")
    entries = {}
    keys = set()
    last = 17819
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 20745 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("active","trigger","spell","static")):
            raise ValueError("Invalid horizon fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 551:
        raise ValueError("Incomplete horizon fixtures")
    return entries

