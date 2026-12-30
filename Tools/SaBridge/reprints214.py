"""Reviewed art variants of cards whose rules were admitted in batch 213."""
from reviewed_reprints import ReviewedReprints


# Each tuple names the previously exercised printing, not a preferred replacement.
# The two SLD art IDs share a rules face. Both IDs must survive a deck round trip.
REVIEW = {
    "Calamity Bearer": ("KHM/125", "PRES/17"),
    "Mise": ("UNH/38", "PAL04/F10"),
    "Jace Beleren": ("CMM/850", "SLD/746", "SLD/746☇", "SLD/1454", "SLD/1454☇"),
    "Kardur, Doomscourge": ("DSC/223", "SLD/1807", "SLD/1807☇"),
    "Reckoner Bankbuster": ("NEO/255", "SLD/1967", "SLD/1967☇"),
    "Zombie Master": ("2ED/138", "SLD/1460", "SLD/1460☇"),
}
BATCH = ReviewedReprints(REVIEW)
EXTRA = BATCH.extra
REVERSIBLE = BATCH.reversible
verify_faces = BATCH.verify_faces
admit = BATCH.admit
