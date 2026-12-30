"""Frozen card identities and bridge evidence for batch 206."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::zenith_tests::zenith_resolution"
DIGEST = "a3aa24595ff7a294d3bf3aa1f9f001c7099fee4cb847745e32989a87796e8661"


@lru_cache(None)
def cases():
    return _read("zenith_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck zenith fixtures before admission")
    entries = {}
    keys = set()
    last = 14894
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 17820 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("active","trigger","spell","static")):
            raise ValueError("Invalid zenith fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 1285:
        raise ValueError("Incomplete zenith fixtures")
    return entries

