"""Frozen card identities and bridge evidence for batch 201."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::solar_tests::solar_resolution"
DIGEST = "3806b37f3614c4669f1fb8c14d0fc65e2bc0b384ca60bd1a42740bb94332cea3"


@lru_cache(None)
def cases():
    return _read("solar_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck solar fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (row["seq"] != 12041 + len(entries) or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("trigger", "active", "spell", "static")):
            raise ValueError("Invalid solar fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    if len(entries) != 639:
        raise ValueError("Incomplete solar fixtures")
    return entries

