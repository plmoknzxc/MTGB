"""Pinned SA entry scenarios for cards requiring alternate faces or level changes."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json
import re

CASE = "wire::zenith_tests::mosaic_resolution"
DIGEST = "8515d29afd74dc171709cc24ba08c1a241f93366ee56bfce45caf9ebb4346bbe"
# These digital cards are in the project's reviewed dictionary. Keep the
# fallback scoped to the four reviewed faces, including each prepared spell.
EXTRA = {"Rootha, Ardent Artisan", "Next Iteration", "Zimone the Calculating", "Simple Subtraction"}


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


def identity(script):
    front = script.partition("\n")[0].removeprefix("Name:")
    if "\nAlternateMode:Split\n" in script:
        return " // ".join(re.findall("^Name:(.+)$", script, re.M))
    return front


# IDs refer to the pinned scenarios below. Level thresholds and prototype
# branches are asserted in mosaic_levels, prepared copies in mosaic_prepare,
# and the two faces (including split modes and Room locks) in mosaic_split.
# Require separate catalog witnesses for attacks, legends, flash, menace,
# prowess and hybrid costs. No feature of an unknown script is inherited.
_WITNESSES = {
    # Alone vs group attack in the Room, four preparation triggers,
    # the attacking prototype's power and the level-six damage threshold.
    "T:Mode:Attacks": (33470, 33487, 33489, 33493, 33513, 33550, 33568),
    "A:AB:AlterAttribute": (33528, 33567, 33617,),
    "A:AB:ChangeZone": (33439, 33588,),
    "A:AB:CopySpellAbility": (33483,),
    "A:AB:Dig": (33427,),
    "A:AB:Draw": (33492, 33527,),
    "A:AB:Effect": (33441,),
    "A:AB:Mana": (33458, 33529,),
    "A:AB:Pump": (33497,),
    "A:AB:PutCounter": (33403, 33429,),
    "A:AB:Token": (33618, 33621,),
    "A:AB:Untap": (33469,),
    "A:SP:DestroyAll": (33415, 33443, 33461, 33481, 33598,),
    "A:SP:Mana": (33412,),
    "A:SP:PumpAll": (
        33508, 33534, 33538, 33578, 33595, 33602, 33604, 33610,
    ),
    "S:Mode:CantBlockBy": (33525, 33680,),
    "cost:ChooseSacrifice": (33617,),
    "effect:ArtifactToken": (
        33394, 33429, 33507, 33517, 33542, 33589, 33621, 33623,
    ),
    "effect:ConditionalSelf": (
        33407, 33420, 33423, 33431, 33456, 33483, 33524, 33525, 33526, 33531, 33532, 33539,
        33553, 33554, 33555, 33556, 33558, 33566, 33568, 33580, 33581, 33629, 33650, 33659,
        33680,
    ),
    "effect:ContinuousKeywords": (33464, 33666,),
    "effect:CreatureAnthem": (33430, 33554, 33631,),
    "effect:CreatureCounterSpell": (
        33390, 33393, 33402, 33414, 33486, 33515, 33523, 33647, 33666,
    ),
    "effect:CreatureToken": (
        33395, 33401, 33402, 33408, 33421, 33422, 33439, 33467, 33468, 33476, 33482, 33490,
        33501, 33505, 33512, 33519, 33520, 33541, 33542, 33548, 33551, 33556, 33567, 33575,
        33577, 33597, 33603, 33609, 33618, 33626, 33630, 33634, 33640, 33641, 33646, 33648,
        33652, 33656, 33663, 33670,
    ),
    "effect:EntrySearch": (33437, 33444, 33455, 33502,),
    "effect:ExiledPower": (33490,),
    "effect:FixedMassDamage": (33500, 33514, 33619,),
    "effect:RemovalLife": (33443, 33490, 33533, 33547,),
    "effect:TargetedCounter": (33421, 33440, 33548, 33603,),
    "effect:TemporarySelfTrigger": (33474,),
}


@lru_cache(None)
def cases():
    data = Path(__file__).with_name("mosaic_cases.jsonl").read_text(encoding="utf8")
    if sha(data) != DIGEST:
        raise ValueError("Review changed multi-face cases")
    rows = {}
    keys = set()
    for seq, line in enumerate(data.splitlines(), 33390):
        r = json.loads(line)
        name = r["name"]
        split = r["group"] == "split"
        if (r["seq"] != seq or name in rows
                or r["group"] not in ("class", "case", "prototype", "leveler", "split", "prepare")
                or r["key"] not in r["printings"] or keys.intersection(r["printings"])
                or r["lane"] != "trigger" or r["part"] != "trigger"
                or len(set(r["printings"])) != len(r["printings"])
                or len(r["faces"]) != (2 if split or r["group"] == "prepare" else 1)
                or len(r["faces"]) != len(r["names"])
                or (" // ".join(r["faces"]) if split else r["faces"][0]) != name
                or (" // ".join(r["names"]) if split else r["names"][0]) != r["zh"]
                or any(not re.search("[一-鿿]", label) for label in r["names"])
                or r.get("play_fixture", r["fixture"])["players"][0]["hand"][:1] != [name]):
            raise ValueError("Invalid multi-face case " + name)
        for key, fingerprint in (("replacement", "trial_sha256"), ("local", "script_sha256")):
            if key in r and (sha(r[key]) != r[fingerprint] or re.findall("^Name:(.+)$", r[key], re.M) != r["faces"]):
                raise ValueError("Changed SA script " + name)
        if "replacement" not in r and r["trial_sha256"] != r["script_sha256"]:
            raise ValueError("Missing SA correction " + name)
        r["verified_features"] = [tag for tag, ids in _WITNESSES.items() if seq in ids]
        rows[name] = r
        keys.update(r["printings"])
    sequences = {r["seq"] for r in rows.values()}
    if any(len(set(ids)) != len(ids) or set(ids) - sequences for ids in _WITNESSES.values()):
        raise ValueError("Invalid Mosaic resolution witness")
    if not rows:
        raise ValueError("Missing multi-face cases")
    return rows


def register(scripts, zh):
    for name, r in cases().items():
        if r["group"] == "split":
            # Keep the lookup key separate from the first Name: in SA's parser.
            # Two different split cards may share a left (or right) half.
            choices = [s for s in scripts.get(r["faces"][0], []) if identity(s) == name]
            if "local" in r:
                if choices:
                    raise ValueError("Review newly upstreamed split card " + name)
                choices = [r["local"]]
            if name in scripts or len(choices) != 1 or sha(choices[0]) != r["script_sha256"]:
                raise ValueError("Ambiguous split card " + name)
            scripts[name] = choices
        elif len(scripts.get(name, [])) != 1 or sha(scripts[name][0]) != r["script_sha256"]:
            raise ValueError("Missing reviewed script " + name)
        if name in EXTRA:
            zh.setdefault(name, r["zh"])
        if zh.get(name) != r["zh"]:
            raise ValueError("Changed names " + name)


def layout(name, key):
    row = cases()[name]
    if key not in row["printings"]:
        raise ValueError(f"Unreviewed multi-face variant {key} for {name}")
    return row["group"]


def verify_printing(name, record):
    group = layout(name, record["key"])
    kind = {"split": "Split", "prepare": "Prepare"}.get(group, "None")
    if (record["ambiguous"] or record["name"] != name or record["splitType"] != kind
            or [f["name"] for f in record["faces"]] != cases()[name]["faces"]):
        raise ValueError("Review face type or order " + record["key"])


def reviewed(card):
    r = cases().get(card["name"])
    if not r or card["prints"] != {k: "other_layout" for k in r["printings"]}:
        return False
    if card["zh"] != r["zh"] and not (card["name"] in EXTRA and not card["zh"]):
        return False
    if r["group"] == "split" and card["script_sha256"] is None:
        # Before registration only the left name was in the upstream lookup.
        return card["probe"] == "unmatched"
    return r["script_sha256"] == card["script_sha256"] and card["probe"] == "loaded"


def runtime(name, script):
    row = cases().get(name)
    if row is None:
        return script
    if sha(script) != row["script_sha256"] or identity(script) != name:
        raise ValueError("Unreviewed source " + name)
    return row.get("replacement", script)


def rules(row, translations):
    def text(n):
        label = translations[n].replace("\\n", "\n").strip()
        if not re.search("[一-鿿]", label):
            raise ValueError("Untranslated face " + n)
        return label
    labels = {}
    if row["group"] == "split":
        labels.update(SplitLeft=text(row["faces"][0]), SplitRight=text(row["faces"][1]))
    if row["group"] == "prepare":
        labels.update(PrepareName=row["names"][1], PrepareRules=text(row["faces"][1]))
    return text(row["name"]), labels
