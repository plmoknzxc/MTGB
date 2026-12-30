"""Pinned SA outcomes for remaining ordinary layouts, including draft-linked permanents."""
from pathlib import Path
from functools import lru_cache
import hashlib
import json

from reviewed_reprints import ReviewedReprints

# Same rules on both sides of the SLD art prints. The two promo editions
# have no search entry. Their full faces must match a reviewed regular copy.
VARIANTS = ReviewedReprints({
    "Estrid, the Masked": ("C18/40", "SLD/1327", "SLD/1327☇"),
    "Helm of Kaldra": ("5DN/131", "MBP/31989", "PRM/31989"),
    "Jinnie Fay, Jetmir's Second": ("SNC/195", "SLD/1510", "SLD/1510☇", "SLD/1556", "SLD/1556☇"),
})

CASE = "wire::zenith_tests::terra_resolution"
DIGEST = "a8c749e9afd47422747ae39e495189db86fc5defa917601df6444fad9f127790"


# Sequence numbers are pinned by DIGEST. Each entry names only the aspects
# covered by the matching branch in terra_perm::check, terra_spell::check or
# terra_walker::branch (one scenario for each loyalty ability). Combat, legend
# choice, cycling and mana costs still require independent catalog receipts.
# migration.missing_mechanic_cases also requires an exact script and the
# individual terra_resolution receipt before consulting these witnesses.
_WITNESSES = {
    "A:AB:Animate": (33147,),
    "A:AB:AnimateAll": (33156,),
    "A:AB:Blight": (33076,),
    "A:AB:ChangeZone": (
        33056, 33121, 33174, 33177, 33312, 33321, 33324, 33377,
    ),
    "A:AB:ChangeZoneAll": (33047, 33211, 33377,),
    "A:AB:Charm": (33189,),
    "A:AB:ChooseCard": (33317,),
    "A:AB:ChooseDirection": (33320,),
    "A:AB:ChooseSector": (33293,),
    "A:AB:CopyPermanent": (33176,),
    "A:AB:DamageAll": (33046,),
    "A:AB:DealDamage": (33071, 33290, 33370,),
    "A:AB:DelayedTrigger": (33325,),
    "A:AB:Destroy": (
        33136, 33137, 33139, 33221, 33233, 33291, 33339, 33355,
    ),
    "A:AB:DestroyAll": (33136,),
    "A:AB:Dig": (
        33057, 33109, 33178, 33290, 33339, 33376, 33377, 33382,
    ),
    "A:AB:Discard": (33046, 33140,),
    "A:AB:Draw": (
        33120, 33129, 33174, 33181, 33183, 33187, 33211, 33226, 33297, 33314, 33317, 33320,
        33324, 33328, 33354,
    ),
    "A:AB:Effect": (
        33045, 33094, 33109, 33137, 33138, 33139, 33147, 33174, 33176, 33178, 33181, 33182,
        33187, 33212, 33291, 33292, 33293, 33315, 33355,
    ),
    "A:AB:GainLife": (33045, 33047, 33073,),
    "A:AB:GenericChoice": (33173,),
    "A:AB:Mana": (33109, 33254, 33258, 33371, 33382,),
    "A:AB:Mill": (33118, 33156,),
    "A:AB:Play": (33056, 33314,),
    "A:AB:Pump": (33136, 33140, 33183, 33212,),
    "A:AB:PumpAll": (33046, 33102, 33221, 33292,),
    "A:AB:PutCounter": (33041, 33043, 33252,),
    "A:AB:PutCounterAll": (33142, 33289,),
    "A:AB:RepeatEach": (33177, 33226, 33321,),
    "A:AB:Sacrifice": (33140,),
    "A:AB:SetState": (33113,),
    "A:AB:Tap": (33312,),
    "A:AB:Token": (
        33045, 33047, 33056, 33057, 33102, 33118, 33129, 33136, 33137, 33138, 33139, 33147,
        33156, 33162, 33176, 33177, 33178, 33181, 33182, 33183, 33211, 33212, 33216, 33221,
        33226, 33244, 33254, 33271, 33272, 33290, 33291, 33292, 33312, 33317, 33321, 33324,
        33355, 33371, 33376, 33377, 33382,
    ),
    "A:AB:Untap": (33138,),
    "A:AB:UntapAll": (33118,),
    "A:SP:Mana": (33265, 33308,),
    "K:Enchant": (
        33073, 33082, 33084, 33093, 33094, 33112, 33161, 33192, 33210, 33232, 33249, 33266,
        33275, 33296, 33316, 33351, 33375,
    ),
    "K:Equip": (33064, 33100, 33162, 33309,),
    "T:Mode:Attacks": (33042, 33075, 33159, 33190, 33194, 33277,),
    "cost:ChooseSacrifice": (33071, 33073, 33189, 33252, 33289, 33328, 33370,),
    "effect:ArtifactToken": (
        33062, 33063, 33146, 33177, 33194, 33198, 33219, 33232, 33256, 33281, 33289,
    ),
    "effect:ConditionalSelf": (33121,),
    "effect:ContinuousKeywords": (33070, 33134, 33242,),
    "effect:CreatureAnthem": (33134, 33328,),
    "effect:CreatureToken": (
        33041, 33042, 33043, 33045, 33046, 33047, 33048, 33049, 33056, 33057, 33063, 33067,
        33070, 33073, 33075, 33083, 33089, 33095, 33096, 33102, 33107, 33109, 33112, 33120,
        33129, 33132, 33136, 33137, 33138, 33139, 33140, 33142, 33143, 33144, 33146, 33147,
        33155, 33156, 33157, 33163, 33166, 33176, 33177, 33178, 33181, 33182, 33183, 33184,
        33186, 33187, 33189, 33194, 33195, 33198, 33206, 33211, 33212, 33216, 33219, 33220,
        33221, 33226, 33227, 33229, 33233, 33237, 33240, 33241, 33244, 33246, 33251, 33253,
        33254, 33263, 33267, 33268, 33269, 33271, 33272, 33276, 33277, 33281, 33284, 33290,
        33291, 33292, 33311, 33314, 33315, 33317, 33319, 33320, 33321, 33322, 33324, 33328,
        33335, 33338, 33339, 33346, 33355, 33356, 33358, 33363, 33370, 33371, 33373, 33376,
        33377, 33379, 33380, 33382, 33389,
    ),
    "effect:GrowthTrigger": (33201, 33319,),
    "effect:TapToken": (33269,),
    "effect:TemporarySelfTrigger": (
        33060, 33061, 33065, 33081, 33133, 33134, 33148, 33164, 33209, 33231, 33234, 33241,
        33306, 33323, 33373,
    ),
}


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


@lru_cache(None)
def cases():
    raw = Path(__file__).with_name("terra_cases.jsonl").read_text(encoding="utf8")
    if digest(raw) != DIGEST:
        raise ValueError("Review changed Terra cases")
    checked = {}
    used = set()
    last = 33040
    for line in raw.splitlines():
        row = json.loads(line)
        name = row["name"]
        if (name in checked or not last < row["seq"] <= 33389
                or row["category"] not in ("perm", "spell", "walker")
                or row["lane"] != "trigger" or row["part"] != "trigger"
                or row["key"] not in row["printings"] or used.intersection(row["printings"])
                or row.get("play_fixture", row["fixture"])["players"][0]["hand"][:1] != [name]
                or len(set(row["printings"])) != len(row["printings"])
                or not row["zh"] or row["zh"] == name):
            raise ValueError("Invalid Terra case " + name)
        if "replacement" in row:
            if (digest(row["replacement"]) != row["trial_sha256"]
                    or row["replacement"].splitlines()[0] != "Name:" + name):
                raise ValueError("Review modified script " + name)
        elif row["trial_sha256"] != row["script_sha256"]:
            raise ValueError("Missing correction for " + name)
        used.update(row["printings"])
        last = row["seq"]
        row["verified_features"] = [tag for tag, ids in _WITNESSES.items() if last in ids]
        checked[name] = row
    sequences = {r["seq"] for r in checked.values()}
    if any(len(set(ids)) != len(ids) or set(ids) - sequences for ids in _WITNESSES.values()):
        raise ValueError("Invalid Terra resolution witness")
    if not checked:
        raise ValueError("Empty Terra batch")
    return checked


def reviewed(card):
    row = cases().get(card["name"])
    return bool(row and row["script_sha256"] == card["script_sha256"]
                and card.get("probe") == "loaded" and card.get("zh") == row["zh"]
                and card["prints"] == {key: prior_status(key) for key in row["printings"]})


def prior_status(key):
    if key in VARIANTS.reversible:
        return "other_layout"
    return "outside_search" if key in VARIANTS.extra else "outside_batch"


def runtime(name, script):
    row = cases().get(name)
    if not row:
        return script
    if digest(script) != row["script_sha256"]:
        raise ValueError("Unexpected script for " + name)
    return row.get("replacement", script)
