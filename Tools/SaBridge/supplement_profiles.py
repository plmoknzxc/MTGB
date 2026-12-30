"""Frozen card identities and bridge evidence for batch 203."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::supplement_tests::supplement_resolution"
DIGEST = "f72cca694c898906fde8c047f91716b974dae25572adefaf047380a70ce0e41c"


@lru_cache(None)
def cases():
    return _read("supplement_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck supplement fixtures before admission")
    entries = {}
    keys = set()
    last = 12679
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 14153 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] != "static"):
            raise ValueError("Invalid supplement fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 70:
        raise ValueError("Incomplete supplement fixtures")
    return entries

