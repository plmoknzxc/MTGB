"""Batch 218. Each reference printing was admitted and replayed in batch 217."""
from reviewed_reprints import ReviewedReprints

REVIEW = {
    "Adrix and Nev, Twincasters": ("C21/336", "SLD/1544", "SLD/1544☇"),
    "Anax and Cymede & Kynaios and Tiro": ("UNK/RZ01a", "MB2/F589"),
    "Anointed Procession": ("AKH/2", "SLD/1511", "SLD/1511☇"),
    "Halving Season": ("UNK/UB", "MB2/F545"),
    "Jaya Ballard, Task Mage": ("PD2/10", "PRES/22"),
    "Monstrous Hound": ("EXO/89", "MBP/32194", "PRM/32194"),
    "Mox Poison": ("UNK/RA11b", "MB2/F608"),
    "Okaun, Eye of Chaos": ("BBD/6", "SLD/380", "SLD/380★", "SLD/380★☇", "SLD/380☇"),
    "Rin and Seri, Inseparable": ("M21/278", "SLD/1508", "SLD/1508☇", "SLD/1554", "SLD/1554☇"),
    "Sakashima of a Thousand Faces": ("CMR/561", "SLD/1541", "SLD/1541☇"),
    "Sewers of Estark": ("PHPR/2", "PRM/35964"),
    "Surgical Extraction": ("2X2/356", "PPRO/2020-2"),
    "Ugin, Eye of the Storms": ("TDM/1", "TDM/382", "TDM/382☇"),
    "Zndrsplt, Eye of Wisdom": ("BBD/5", "SLD/379", "SLD/379★", "SLD/379★☇", "SLD/379☇"),
}
BATCH = ReviewedReprints(REVIEW)
