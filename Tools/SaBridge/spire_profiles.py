"""Frozen card identities and bridge evidence for batch 217."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::zenith_tests::spire_resolution"
DIGEST = "8a84dbb830abf7124f769b306c348fbc2743d718b4e36be2a1491ef755a6769b"


@lru_cache(None)
def cases():
    return _read("spire_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck spire fixtures before admission")
    entries = {}
    keys = set()
    last = 30566
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 32685 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("active","trigger","spell","static")):
            raise ValueError("Invalid spire fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 2118:
        raise ValueError("Incomplete spire fixtures")
    return entries

