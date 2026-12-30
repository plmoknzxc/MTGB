"""Frozen card identities and bridge evidence for batch 199."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
CASE = "wire::pulse_tests::pulse_resolution"
DIGEST = "3def8bfed1fd83424a4aa9df1eee6c35143312ddefa92a6178e7f487353d8e52"


@lru_cache(None)
def cases():
    return _read("pulse_cases.jsonl", DIGEST)


def _read(filename, digest):
    raw = (HERE / filename).read_text(encoding="utf8")
    if hashlib.sha256(raw.encode()).hexdigest() != digest:
        raise ValueError("Recheck pulse fixtures before admission")
    entries = {}
    keys = set()
    for line in raw.splitlines():
        row = json.loads(line)
        n = row["name"]
        if (row["seq"] != 10698 + len(entries) or n in entries or row["key"] in keys or
                row["fixture"]["players"][0]["hand"][0] != n or
                row["lane"] not in ("trigger", "active", "spell", "static")):
            raise ValueError("Invalid pulse fixture: " + n)
        entries[n] = row
        keys.add(row["key"])
    if len(entries) != 500:
        raise ValueError("Incomplete pulse fixtures")
    return entries

