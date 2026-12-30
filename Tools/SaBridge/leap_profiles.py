"""Frozen card identities and bridge evidence for batch 191."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::leap_tests::leap_resolution"
DIGEST = "cc7827804fe0ad84b0ada72108c20d99c10929b86f1139b01d8fbe432ed04719"


@lru_cache(None)
def cases():
    return _read("leap_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck leap fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("arrival", "trigger", "tap", "cast", "static")):
            raise ValueError("Invalid leap fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    return entries

