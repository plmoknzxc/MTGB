"""Frozen card identities and bridge evidence for batch 193."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::crest_tests::crest_resolution"
DIGEST = "dc1cc2c9fc714e98c4126ab4e4c1083124d1ebf3b7a88c24e7a672c9a7eed44a"


@lru_cache(None)
def cases():
    return _read("crest_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck crest fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (row["seq"] != 5000 + len(entries) or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("arrival", "trigger", "active", "spell", "static")):
            raise ValueError("Invalid crest fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    if len(entries) != 500:
        raise ValueError("Incomplete crest fixtures")
    return entries

