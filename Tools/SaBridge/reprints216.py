"""Batch 216. The first key in each tuple was exercised in batch 215."""
from reviewed_reprints import ReviewedReprints

REVIEW = {
    "Ajani Goldmane": ("LRW/1", "SLD/1453", "SLD/1453☇", "SLD/745", "SLD/745☇"),
    "Arena": ("MB2/239", "MBP/35958", "PRM/35958"),
    "Chandra Nalaar": ("DD2/34", "SLD/1456", "SLD/1456☇", "SLD/748", "SLD/748☇"),
    "Felidar Sovereign": ("BFZ/26", "PRES/3"),
    "Garruk Wildspeaker": ("CMD/157", "SLD/1457", "SLD/1457☇", "SLD/749", "SLD/749☇"),
    "Grimgrin, Corpse-Born": ("INR/239", "SLD/1461", "SLD/1461☇"),
    "Mechtitan Core": ("NEO/249", "SLD/1965", "SLD/1965☇"),
    "Nissa, Voice of Zendikar": ("DDR/1", "NEC/122"),
    "Opportunistic Dragon": ("AFC/134", "PRES/25"),
    "Questing Phelddagrif": ("PLS/119", "MBP/36234", "PRM/36234"),
    "Stitch in Time": ("GK1/43", "SLD/382", "SLD/382☇"),
    "Teferi's Ageless Insight": ("J25/371", "SLD/2214", "SLD/2214☇"),
    "Terastodon": ("2XM/182", "PRES/36"),
}
BATCH = ReviewedReprints(REVIEW)
