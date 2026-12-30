"""Frozen card identities and bridge evidence for batch 213."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::zenith_tests::mesa_resolution"
DIGEST = "8e268f2651e470899e8d5f300e4fdc3b8acf3931d788ffbb32749c127c33865b"


@lru_cache(None)
def cases():
    return _read("mesa_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck mesa fixtures before admission")
    entries = {}
    keys = set()
    last = 26441
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 28572 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("active","trigger","spell","static")):
            raise ValueError("Invalid mesa fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 2130:
        raise ValueError("Incomplete mesa fixtures")
    return entries

