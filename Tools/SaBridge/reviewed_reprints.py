"""Exact, versioned printing aliases for already validated single-rule-face cards."""
import json


class ReviewedReprints:
    def __init__(self, review, *, legacy_scripts=None):
        self.review = review
        self.legacy_scripts = dict(legacy_scripts or {})
        if not self.legacy_scripts.keys() <= review.keys():
            raise ValueError("Legacy script without reviewed printings")
        self.extra = {key: name for name, keys in review.items() for key in keys[1:]}
        if len(self.extra) != sum(len(keys) - 1 for keys in review.values()):
            raise ValueError("Duplicate reviewed printing")
        self.reversible = {key for key in self.extra if key + "☇" in self.extra}
        if any(k.endswith("☇") and k[:-1] not in self.reversible for k in self.extra):
            raise ValueError("Missing reversible front")

    def verify_faces(self, records, index):
        for name, (base, *variants) in self.review.items():
            if index.get(base) != name:
                raise ValueError(f"Missing reviewed SA reference: {base}")
            for key in [base, *variants]:
                row = records.get(key)
                if (not row or row["name"] != name or row["ambiguous"] or row["splitType"] != "None"
                        or len(row["faces"]) != 1 or row["faces"][0]["name"] != name
                        or row["faces"] != records[base]["faces"]
                        or row["deckLimit"] != records[base]["deckLimit"]):
                    raise ValueError(f"Review SA variant identity: {key}")

    def admit(self, catalog, index, search, deferred):
        # Only the reviewed reversible fronts have search metadata.
        if (search & self.extra.keys() != self.reversible or not self.extra.keys().isdisjoint(index)
                or {k: (reason, n) for reason, n, k in deferred if k in self.extra}
                != {k: ("other_layout", self.extra[k]) for k in self.reversible}):
            raise ValueError("Changed reprint search coverage")
        required = {key for keys in self.review.values() for key in keys}
        records = {}
        with catalog.open(encoding="utf-8-sig") as stream:
            for line in stream:
                row = json.loads(line)
                key = row["key"]
                if key in required:
                    if key in records:
                        raise ValueError(f"Duplicate SA variant: {key}")
                    records[key] = row
        self.verify_faces(records, index)
        index.update(self.extra)
        deferred[:] = [d for d in deferred if d[2] not in self.reversible]
