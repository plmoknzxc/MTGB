"""Frozen card identities and bridge evidence for batch 189."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::surge_tests::surge_resolution"
DIGEST = "82dd32fc78717e650087a87ae26c5e7341348a80d7d9db46e920a4b95dd095a4"


@lru_cache(None)
def cases():
    return _read("surge_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck surge fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("trigger", "tap", "cast", "static")):
            raise ValueError("Invalid surge fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    return entries

