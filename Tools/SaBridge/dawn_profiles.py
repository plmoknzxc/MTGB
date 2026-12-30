"""Frozen card identities and bridge evidence for batch 204."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::dawn_tests::dawn_resolution"
DIGEST = "6d0c4b8d7f3385076bb86c8c0ee67efbe51c0306513368732c7c0dfb3fdb6295"


@lru_cache(None)
def cases():
    return _read("dawn_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck dawn fixtures before admission")
    entries = {}
    keys = set()
    last = 14152
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 14376 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("active","trigger","spell")):
            raise ValueError("Invalid dawn fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 223:
        raise ValueError("Incomplete dawn fixtures")
    return entries

