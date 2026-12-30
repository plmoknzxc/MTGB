"""Double-faced cards. Only reviewed face pairs and their exact prints can be promoted."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json
import re

CASE = "wire::zenith_tests::eclipse_resolution"
DIGEST = "e2a6bde5508288fa0dddf3ff3ebcc6890c346478fcdd03d935c97f628058d278"
EXTRA = {"Magik, Illyana Rasputin", "Darkchild, Demon Uncaged"}
LAYOUT = {"transform": "Transform", "modal_dfc": "Modal"}
VANILLA = {"Markov's Servant", "Awoken Demon", "Kaslem's Strider", "Skin Shedder"}
# Reviewed per-card witnesses in eclipse_dawn, eclipse_dusk and eclipse_moon.
# Creature combat and legend checks for front faces stay with the generic
# suites. Reverse-only characteristics require the real face transition.
_WITNESSES = {
    "A:AB:AddTurn": (
        34042,
    ),
    "A:AB:Animate": (
        33697, 33914, 33955, 33986, 34017,
    ),
    "A:AB:ChangeZone": (
        33691, 33745, 33749, 33755, 33766, 33782, 33803, 33828, 33839, 33840, 33858, 33888,
        33893, 33894, 33896, 33897, 33921, 33935, 33946, 33965, 33972, 33986, 33999, 34019,
        34026, 34033, 34035, 34078, 34079, 34081, 34083, 34096,
    ),
    "A:AB:ChangeZoneAll": (
        33800, 34081,
    ),
    "A:AB:ChooseCard": (
        33958, 33964, 34081,
    ),
    "A:AB:ChooseType": (
        33955,
    ),
    "A:AB:CopyPermanent": (
        33794, 33813,
    ),
    "A:AB:CopySpellAbility": (
        33880,
    ),
    "A:AB:Counter": (
        33929,
    ),
    "A:AB:DealDamage": (
        33693, 33696, 33704, 33709, 33739, 33760, 33804, 33861, 33946, 33964, 33978, 33986,
        34012, 34082, 34095,
    ),
    "A:AB:DelayedTrigger": (
        33810,
    ),
    "A:AB:Destroy": (
        33813, 33960,
    ),
    "A:AB:Dig": (
        33718, 33775, 33798, 33819, 33906, 33910, 33946, 33947, 33978, 33992, 34014, 34058,
        34069,
    ),
    "A:AB:DigUntil": (
        33968,
    ),
    "A:AB:Discard": (
        33921, 33935,
    ),
    "A:AB:Draw": (
        33695, 33705, 33727, 33732, 33743, 33749, 33776, 33779, 33811, 33828, 33870, 33885,
        33886, 33891, 33931, 33942, 33946, 33968, 33985, 33986, 34014, 34026, 34029, 34065,
    ),
    "A:AB:Effect": (
        33696, 33697, 33716, 33793, 33814, 33870, 33885, 33895, 33914, 33921, 33935, 33978,
        33986, 34026, 34029,
    ),
    "A:AB:Explore": (
        33922,
    ),
    "A:AB:Fight": (
        33760,
    ),
    "A:AB:GainControl": (
        34012,
    ),
    "A:AB:GainLife": (
        33695, 33738,
    ),
    "A:AB:GenericChoice": (
        34032,
    ),
    "A:AB:LoseLife": (
        33736, 33738, 33984,
    ),
    "A:AB:Mana": (
        33685, 33695, 33697, 33705, 33708, 33728, 33730, 33749, 33754, 33756, 33772, 33773,
        33787, 33793, 33801, 33810, 33811, 33816, 33820, 33837, 33882, 33892, 33897, 33910,
        33919, 33920, 33931, 33943, 33950, 33951, 33952, 33953, 33958, 33964, 33971, 33972,
        33990, 33992, 34002, 34020, 34022, 34029, 34035, 34037, 34038, 34039, 34043, 34052,
        34065, 34069, 34073, 34082, 34100, 34102, 34103,
    ),
    "A:AB:Mill": (
        33700, 33814, 33955, 33965, 34055, 34098,
    ),
    "A:AB:MoveCounter": (
        33719,
    ),
    "A:AB:Phases": (
        33837,
    ),
    "A:AB:Play": (
        33885,
    ),
    "A:AB:Pump": (
        33689, 33696, 33724, 33773, 33796, 33799, 33820, 33843, 33885, 33891, 33914, 33928,
        33955, 33963, 34003, 34062, 34063, 34064, 34085, 34104,
    ),
    "A:AB:PumpAll": (
        33696, 33796, 33804, 33830, 33856, 33993,
    ),
    "A:AB:PutCounter": (
        33800, 33837, 33838, 33925, 33936, 33998,
    ),
    "A:AB:PutCounterAll": (
        33688, 33998, 34002,
    ),
    "A:AB:Regenerate": (
        34074,
    ),
    "A:AB:RepeatEach": (
        33688, 34081,
    ),
    "A:AB:Sacrifice": (
        33804, 33901,
    ),
    "A:AB:Scry": (
        34065,
    ),
    "A:AB:SetState": (
        33681, 33685, 33686, 33692, 33704, 33708, 33721, 33723, 33725, 33732, 33735, 33742,
        33747, 33748, 33777, 33783, 33789, 33808, 33819, 33824, 33827, 33829, 33831, 33890,
        33892, 33904, 33905, 33908, 33909, 33926, 33931, 33936, 33940, 33943, 33945, 33948,
        33950, 33951, 33952, 33953, 33957, 33966, 33967, 33969, 33974, 33980, 33984, 33985,
        33996, 34000, 34007, 34010, 34021, 34027, 34028, 34029, 34053, 34058, 34064, 34073,
        34075, 34085, 34094, 34103,
    ),
    "A:AB:Tap": (
        33727, 33870, 33942,
    ),
    "A:AB:Token": (
        33688, 33696, 33697, 33723, 33741, 33791, 33804, 33810, 33813, 33866, 33906, 33919,
        33930, 33947, 33955, 33965, 34012, 34044, 34103,
    ),
    "A:AB:Untap": (
        33947, 34032, 34035,
    ),
    "K:CARDNAME can't block.": (
        34095,
    ),
    "K:Crew": (
        33708, 33749, 33751, 33860, 34001, 34017, 34098,
    ),
    "K:Enchant": (
        33684, 33715, 33731, 33757, 33768, 33771, 33774, 33795, 33818, 33897, 33900, 33907,
        33918, 33937, 33938, 33975, 34006, 34013, 34068, 34084,
    ),
    "K:Equip": (
        33755, 33767, 33772, 33781, 33821, 33825, 33842, 33869, 33944, 33962, 34004, 34059,
    ),
    "K:Flash": (
        33681, 33694, 33842, 33858, 33909, 33922, 34017,
    ),
    "K:Hexproof": (
        33700, 33701, 33783, 33940, 34055,
    ),
    "K:Intimidate": (
        33781, 33806,
    ),
    "K:Menace": (
        33725, 33747, 33777, 33797, 33800, 33805, 33817, 33850, 33855, 33889, 33945, 33948,
        33954, 33997, 33999, 34018, 34032, 34046, 34049, 34055, 34071, 34080, 34087, 34091,
        34092,
    ),
    "K:Prowess": (
        33756, 33759, 33873, 33905, 33940,
    ),
    "S:Mode:CantBlockBy": (
        33765, 33783, 33818, 33836, 33924, 33948, 34000, 34014, 34023, 34024, 34076, 34098,
    ),
    "T:Mode:Attacks": (
        33681, 33685, 33708, 33714, 33715, 33737, 33748, 33749, 33754, 33768, 33771, 33777,
        33784, 33785, 33808, 33809, 33811, 33812, 33817, 33837, 33844, 33855, 33869, 33876,
        33884, 33895, 33901, 33903, 33926, 33933, 33959, 33960, 33961, 33962, 33973, 33976,
        33987, 33994, 33996, 34010, 34021, 34026, 34031, 34034, 34037, 34041, 34046, 34048,
        34055, 34062, 34066, 34071, 34072, 34090, 34091, 34092,
    ),
    "cost:ChooseSacrifice": (
        33695, 33704, 33736, 33776, 33791, 33800, 33837, 33891, 33967, 33980, 34002, 34003,
        34029, 34065,
    ),
    "effect:ArtifactToken": (
        33759, 33763, 33854, 33984, 34002, 34003, 34012, 34020, 34026, 34065, 34078, 34093,
    ),
    "effect:ConditionalSelf": (
        33690, 33691, 33699, 33712, 33726, 33845, 33860, 33865, 33877, 33882, 33898, 33910,
        33934, 33949, 33988, 34027, 34038,
    ),
    "effect:ContinuousKeywords": (
        33729, 33740, 33770, 33780, 33787, 33821, 33838, 33878, 34075, 34088,
    ),
    "effect:CreatureAnthem": (
        33729, 33741, 33744, 33846, 33851, 33878, 33932, 33968, 33995, 34075, 34101,
    ),
    "effect:CreatureToken": (
        33685, 33688, 33696, 33697, 33721, 33723, 33730, 33731, 33741, 33744, 33766, 33769,
        33771, 33772, 33778, 33791, 33792, 33794, 33804, 33810, 33813, 33822, 33840, 33841,
        33844, 33851, 33858, 33860, 33864, 33866, 33870, 33874, 33878, 33891, 33898, 33906,
        33912, 33919, 33921, 33930, 33932, 33955, 33965, 33966, 33969, 33970, 33986, 34000,
        34005, 34015, 34031, 34034, 34042, 34044, 34048, 34052, 34062, 34066, 34080, 34101,
        34102, 34103,
    ),
    "effect:EntrySearch": (
        33692, 33744, 33840, 33877, 33947, 34096,
    ),
    "effect:FilterMana": (
        33943,
    ),
    "effect:GrowthTrigger": (
        33693, 33703, 33732, 33761, 33781, 33819, 33833, 33850, 33879, 33926, 33973, 34037,
        34061, 34079, 34090,
    ),
    "effect:LegendaryCreature": (
        33781, 33855, 33857, 33874, 33877, 33879, 34003, 34042, 34043, 34044, 34045, 34049,
        34055, 34103,
    ),
    "effect:RemovalLife": (
        33965,
    ),
    "effect:SelfRegeneration": (
        34074,
    ),
    "effect:TargetedCounter": (
        33847, 33867, 33868, 33887, 33936, 34096,
    ),
    "effect:TemporarySelfTrigger": (
        33722, 33859, 34016,
    ),
    "type:Creature": (
        33691, 33700, 33706, 33711, 33712, 33726, 33754, 33755, 33757, 33770, 33781, 33786,
        33788, 33794, 33828, 33833, 33837, 33848, 33850, 33852, 33853, 33854, 33855, 33857,
        33859, 33862, 33863, 33865, 33866, 33867, 33868, 33871, 33872, 33873, 33874, 33876,
        33877, 33879, 33881, 33882, 33883, 33884, 33887, 33898, 33899, 33913, 33920, 33934,
        33943, 33954, 33959, 33989, 34003, 34005, 34006, 34014, 34019, 34022, 34025, 34031,
        34036, 34040, 34041, 34042, 34043, 34044, 34045, 34046, 34047, 34048, 34049, 34050,
        34055, 34066, 34077, 34091, 34103,
    ),
}


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


@lru_cache(None)
def cases():
    data = Path(__file__).with_name("eclipse_cases.jsonl").read_text(encoding="utf8")
    if sha(data) != DIGEST:
        raise ValueError("Review changed DFC scenarios")
    rows = {}
    keys = set()
    for seq, line in enumerate(data.splitlines(), 33681):
        r = json.loads(line)
        name = r["name"]
        if (r["seq"] != seq or name in rows or r["group"] not in LAYOUT
                or r["family"] not in ("moon", "dawn", "dusk")
                or r["key"] not in r["printings"] or keys.intersection(r["printings"])
                or len(set(r["printings"])) != len(r["printings"])
                or len(r["faces"]) != 2 or len(r["names"]) != 2
                or r["faces"][0] != name or r["names"][0] != r["zh"]
                or any(not re.search("[一-鿿]", k) for k in r["names"])
                or r.get("play_fixture", r["fixture"])["players"][0]["hand"][:1] != [name]):
            raise ValueError("Invalid DFC fixture " + name)
        r["verified_features"] = [tag for tag, entries in _WITNESSES.items() if seq in entries]
        rows[name] = r
        keys.update(r["printings"])
    if len(rows) != 426 or len(keys) != 1050:
        raise ValueError("Incomplete DFC batch")
    return rows


def runtime(name, script):
    r = cases().get(name)
    if not r:
        return script
    live = r.get("replacement", script)
    mode = "Modal" if r["group"] == "modal_dfc" else "DoubleFaced"
    if (sha(script) != r["script_sha256"] or sha(live) != r["trial_sha256"]
            or re.findall("^Name:(.+)$", live, re.M) != r["faces"]
            or re.findall("^AlternateMode:(.+)$", live, re.M) != [mode]):
        raise ValueError("Unreviewed DFC source " + name)
    return live


def register(scripts, zh):
    for name, row in cases().items():
        script, = scripts[name]
        runtime(name, script)
        for k, label in zip(row["faces"], row["names"]):
            if k in EXTRA:
                zh.setdefault(k, label)
            if zh.get(k) != label:
                raise ValueError("Changed DFC label " + k)


def layout(name, key):
    row = cases()[name]
    if key not in row["printings"]:
        raise ValueError("Unreviewed DFC variant " + key)
    return row["group"]


def verify_printing(name, record):
    group = layout(name, record["key"])
    if (record["ambiguous"] or record["name"] != name or record["splitType"] != LAYOUT[group]
            or [f["name"] for f in record["faces"]] != cases()[name]["faces"]):
        raise ValueError("Review DFC faces " + record["key"])


def reviewed(card):
    r = cases().get(card["name"])
    return bool(r and card["prints"] == dict.fromkeys(r["printings"], "other_layout")
                and (card["zh"] == r["zh"] or card["name"] in EXTRA and not card["zh"])
                and card["script_sha256"] == r["script_sha256"] and card["probe"] == "loaded")


def rules(row, translations):
    def text(n):
        label = translations.get(n, "").replace("\\n", "\n").strip()
        if not re.search("[一-鿿]", label) and n not in VANILLA:
            raise ValueError("Untranslated face " + n)
        return label
    front, back = map(text, row["faces"])
    fields = dict(ReverseName=row["names"][1], ReverseRules=back)
    if row["group"] == "modal_dfc":
        fields.update(FrontSpell=row["names"][0], SideSpell=row["names"][1],
                      FrontRules=front, SideRules=back)
    return front, fields
