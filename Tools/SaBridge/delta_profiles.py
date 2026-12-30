"""Frozen card identities and bridge evidence for batch 197."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::delta_tests::delta_resolution"
DIGEST = "4a4469f2952123b5e3c2b1e65c3e9aaf4779c065759f1c25df230affba4cf57a"


@lru_cache(None)
def cases():
    return _read("delta_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck delta fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (row["seq"] != 7500 + len(entries) or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("arrival", "trigger", "active", "spell", "static", "response")):
            raise ValueError("Invalid delta fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    if len(entries) != 1450:
        raise ValueError("Incomplete delta fixtures")
    return entries

