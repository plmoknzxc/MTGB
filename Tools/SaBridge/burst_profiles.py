"""Frozen card identities and bridge evidence for batches 187 and 188."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::burst_tests::burst_resolution"
DIGEST = "c8ca80e31351c582736aa69ddf4788edfc7b298b200d1c4b8a841fd18879562d"


@lru_cache(None)
def cases():
    return _read("burst_cases.jsonl", DIGEST)


RECOVERY_CASE = "wire::burst_tests::recovery_resolution"


@lru_cache(None)
def recovered():
    return _read("recovery_cases.jsonl", "7bb5c7d63677ee434be66cd374ee99f56a3199ea0489336a2b806094973c945e")


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck burst fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("turn", "use", "move", "spell")):
            raise ValueError("Invalid burst fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    return entries

