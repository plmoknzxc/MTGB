"""Printing-only releases are cumulative at build time and isolated during verification."""
from reviewed_reprints import ReviewedReprints
import reprints214
import reprints216
import reprints218
import reprints219

BATCHES = {214: reprints214.BATCH, 216: reprints216.BATCH, 218: reprints218.BATCH,
           219: reprints219.BATCH}
REVERSIBLE = set().union(*(b.reversible for b in BATCHES.values()))


def admit_through(number, catalog, accepted, index, search, deferred):
    # Scan the full printing catalog once, even when replaying several releases.
    review = {}
    for release, batch in BATCHES.items():
        if number >= release and all(name in accepted for name in batch.review):
            for name, (base, *variants) in batch.review.items():
                review[name] = (*review.get(name, (base,)), *variants)
    if review:
        ReviewedReprints(review).admit(catalog, index, search, deferred)
