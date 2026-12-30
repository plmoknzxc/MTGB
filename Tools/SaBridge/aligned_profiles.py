"""Reviewed aliases, catalog-only printings and uncommon layouts for batch 226."""
from functools import lru_cache
from pathlib import Path
import hashlib
import json
import re

CASE = "wire::zenith_tests::aligned_resolution"
DIGEST = "50a86d3df173a9b4a474d319c238da22d06c8bac384a56c8e7e7261745c96a17"
MODES = {"None": [], "Adventure": ["Adventure"], "Transform": ["DoubleFaced"], "Vengeance": ["Vengeance"]}
RULES = {
    "Hela, Mistress of Darkness": "每当任一牌手在你的回合失去生命时，你可以派出等量已横置的2/2黑色灵俑衍生生物。每回合只能如此作一次。",
    "Dark Tutor": "复仇（只能从你的坟墓场施放此咒语。然后将它放逐。）\n从你的牌库中搜寻一张牌，选择一项，然后洗牌。你失去3点生命。\n•将该牌置于你手上。\n•将该牌置入你的坟墓场。",
    "Jace's Saga": "I — 此传纪获得「{T}：加{U}。」\nII — 此传纪获得「{U}，{T}：将一张名为杰斯的哨卫的牌咒法进战场。」\nIII — 强化杰斯3。",
}


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


@lru_cache(None)
def cases():
    data = Path(__file__).with_name("aligned_cases.jsonl").read_text(encoding="utf8")
    if sha(data) != DIGEST:
        raise ValueError("Review changed physical printings or fixtures for batch 226")
    rows, keys = {}, set()
    for seq, line in enumerate(data.splitlines(), 34403):
        r = json.loads(line)
        n = r["name"]
        if (r["seq"] != seq or n in rows or r["group"] not in MODES
                or r["key"] not in r["printings"] or keys.intersection(r["printings"])
                or len(set(r["printings"])) != len(r["printings"])
                or sorted(r["identity"]) != sorted(r["printings"]) or sorted(r["prior"]) != sorted(r["printings"])
                or len(r["faces"]) != 1 + (r["group"] != "None")
                or len(r["faces"]) != len(r["names"])
                or r["faces"][0] != n or r["names"][0] != r["zh"]
                or any(not re.search("[一-鿿]", k) for k in r["names"])
                or r["play_fixture"]["players"][0]["hand"][:1] != [n]):
            raise ValueError("Invalid aligned fixture " + n)
        rows[n] = r
        keys.update(r["printings"])
    if len(rows) != 61 or len(keys) != 105:
        raise ValueError("Incomplete batch 226")
    return rows


def runtime(name, script):
    r = cases().get(name)
    if not r:
        return script
    live = r.get("replacement", script)
    if (sha(script) != r["script_sha256"] or sha(live) != r["trial_sha256"]
            or re.findall("^Name:(.+)$", live, re.M) != r["faces"]
            or re.findall("^AlternateMode:(.+)$", live, re.M) != MODES[r["group"]]):
        raise ValueError("Unreviewed aligned source " + name)
    return live


def register(scripts, zh):
    for name, r in cases().items():
        if name == "Bind":
            # Bind // Liberate remains a different physical printing indexed by mosaic.
            split, = scripts["Bind // Liberate"]
            if len(scripts[name]) != 2 or scripts[name].count(split) != 1:
                raise ValueError("Review Bind and Bind // Liberate separately")
            scripts[name] = [s for s in scripts[name] if s != split]
        if "local" in r:
            source, = scripts[r["source_name"]]
            tag = "Variant:UniversesWithin:FlavorName:" + name
            if (scripts.get(name) or sha(source) != r["source_sha256"]
                    or (r["alias"] == "flavor" and tag not in source.splitlines())):
                raise ValueError("Review changed alternate name " + name)
            scripts[name] = [r["local"]]
        script, = scripts[name]
        runtime(name, script)
        for face, label in zip(r["faces"], r["names"]):
            if face in RULES:
                zh.setdefault(face, label)
            if zh.get(face) != label:
                raise ValueError("Changed aligned label " + face)


def verify_printing(name, record):
    row = cases()[name]
    if (record["ambiguous"] or record["name"] != name or record["splitType"] != row["group"]
            or row["identity"].get(record["key"]) != sha(json.dumps(record["faces"], sort_keys=True))):
        raise ValueError("Review printing " + record["key"])


def layout(name, key):
    return cases()[name]["search"][key]


def admit(path, modules, index, seen):
    if not cases().keys() <= modules.keys():
        raise ValueError("Incomplete aligned profiles")
    todo = {key: name for name, r in cases().items() for key in r["printings"]}
    in_search = {key for r in cases().values() for key in r["search"]}
    if (seen & todo.keys() != in_search or index.keys() & todo.keys() != in_search
            or any(index[k] != todo[k] for k in in_search)):
        raise ValueError("Changed aligned search membership")
    with path.open(encoding="utf-8-sig") as h:
        for line in h:
            record = json.loads(line)
            key = record["key"]
            if key in todo:
                name = todo.pop(key)
                verify_printing(name, record)
                index[key] = name
    if todo:
        raise ValueError("Missing aligned printing " + min(todo))


def reviewed(card):
    row = cases().get(card["name"])
    if not row or card["prints"] != row["prior"] or card["zh"] != row["prior_zh"]:
        return False
    if "local" in row or card["name"] == "Bind":
        return card["script_sha256"] is None and card["probe"] == "unmatched"
    return card["script_sha256"] == row["script_sha256"] and card["probe"] == "loaded"


# Some Universes Within translations still refer to the alternate character.
# Replace only the reviewed references on that printing, including each back face.
REFERENCES = {
    17: ("嚎吼异兽",), 35: ("长矛贤者逃兵索菲娜",), 37: ("神秘剑师泽希", "泽希"),
    49: ("克星狂信者韩思克",), 55: ("塔迪亚",), 59: ("辟路枭头熊卡萨", "卡萨"),
    64: ("巴尔丁",), 67: ("遭祟法师塞西莉",), 83: ("埃文",), 90: ("机伶官员格雷戈",),
    97: ("风暴锐袭伊玛德", "伊玛德"), 98: ("海温古实验室", "海温古秘室"),
    101: ("尤林",), 112: ("星火焦烟艾莎", "艾莎"), 119: ("夜幕炼金术士比约纳",),
    125: ("敌意拾荒客恩基拉", "恩基拉"), 128: ("雅维诺",), 135: ("残酷操弄师马利克",),
    165: ("艾维欣坚卫格雷蒙德",), 168: ("焦红力士维卡",), 233: ("骑兵教士维诺格",),
    241: ("暴力斗士玛丽卡", "玛丽卡"),
}


def rules(row, translations):
    def text(n):
        label = translations.get(n, RULES.get(n, "")).replace("\\n", "\n").strip()
        if not re.search("[一-鿿]", label):
            raise ValueError("Untranslated aligned rules " + n)
        if n == "Stone Drake":
            # Preserve SA mode numbers when a translation lacks the two bullets.
            label = re.sub(r"^(分心～|迷惑～)", r"•\1", label, flags=re.M)
        if row["alias"] == "flavor":
            for prior in REFERENCES.get(row["aligned"], ()):
                label = label.replace(prior, row["names"][row["faces"].index(n)])
        return label.replace(" VERT ", "｜")
    front, fields = text(row["name"]), {}
    if row["group"] == "Transform":
        fields.update(ReverseName=row["names"][1], ReverseRules=text(row["faces"][1]))
    else:
        fields["AlignedRules"] = front
    if row["group"] in ("Adventure", "Vengeance"):
        fields.update(FrontSpell=row["names"][0], SideSpell=row["names"][1],
                      FrontRules=front, SideRules=text(row["faces"][1]))
    return front, fields
