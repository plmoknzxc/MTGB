"""Frozen card identities and bridge evidence for batch 210."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::zenith_tests::ridge_resolution"
DIGEST = "a5129967de97d79a07d0c713520bef9a776d18448dbb9109dfc7983c44fb1e34"


@lru_cache(None)
def cases():
    return _read("ridge_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck ridge fixtures before admission")
    entries = {}
    keys = set()
    last = 22922
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (not last < row["seq"] < 24012 or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("active","trigger","spell","static")):
            raise ValueError("Invalid ridge fixture: " + n)
        entries[n] = row
        last = row["seq"]
        keys.add(row["key"])
    if len(entries) != 190:
        raise ValueError("Incomplete ridge fixtures")
    return entries

