"""Read the same supplemental lines as Unity for explicitly matched single printings."""
from functools import lru_cache
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
REVIEW = json.loads((HERE/"review165.json").read_bytes())
GENERATED = {
    "Seed of Hope": ("ec63b2a574a30ec9a6da9a3074859dc84e5a9a7a748c4d8793a8d27156bacfa3",
                      "磨两张牌。你可以将其中一张永久物牌置于手上。你获得2点生命。"),
    "Aria of Flame": ("5ab30278ac204f268e967c6562287345a1e84b618bdbc01468640368c16fb3f5",
                       "此结界进场时，每位对手各获得10点生命。\n每当你施放瞬间或法术咒语时，在此结界上放置一个歌词指示物，然后它对目标牌手或鹏洛客造成等同于其上歌词指示物数量的伤害。")
}
TOKENS = {"Rise from the Nether": ("b_3_1_mindless_one","无心者",4),
          "Oko, Lord of the Fae": ("w_2_2_ox","牛",1),
          "Quintorius, Fate Splitter": ("cadet","学员",0)}

def sha(s):
    return hashlib.sha256(s.encode()).hexdigest()


@lru_cache(maxsize=1)
def translations():
    lines = (HERE.parents[1]/"Assets/StreamingAssets/CardTranslations/zh-CN.review.txt").read_text(encoding="utf-8-sig")
    result={}
    for line in lines.splitlines():
        name=line.partition("|")[0]
        if name not in REVIEW:
            continue
        _,label,_,rules=line.split("|")
        if not label or not rules or name in result or sha(line)!=REVIEW[name][2]:
            raise ValueError("Review changed Chinese text: "+name)
        result[name]=(label,rules)
    if result.keys()!=REVIEW.keys():
        raise ValueError("Incomplete supplemental translations")
    return result


def reviewed(row):
    name=row["name"]
    if name not in REVIEW:
        return False
    key,digest,_=REVIEW[name]
    return (row["status"]==("load_error" if name=="Salvaged Imitations" else "translation_review")
            and row["prints"]=={key:"outside_batch"} and row["script_sha256"]==digest)


def runtime(name, script):
    if name not in REVIEW:
        return script
    if sha(script)!=REVIEW[name][1]:
        raise ValueError("Review changed script: "+name)
    if name=="Salvaged Imitations":
        return script.replace("Cost$ XMin1 X G U |", "Cost$ XMin1 X R G |")
    if name=="Gargantos, the Endbringer":
        return script.replace("Defined$ Player.Opponent+Other |", "Defined$ OppNonTriggeredTarget |")
    if name=="Diabolic Formula":
        return script.replace("ValidCards$ Creature.YouOwn |", "ValidCards$ Instant.YouOwn,Sorcery.YouOwn |")
    if name=="Bend Mortal Limits":
        return script.replace("Mandatory$ True | SubAbility$ DBConjure","SubAbility$ DBConjure")
    return script


def profile(script):
    name=script.partition("\n")[0][5:]
    if name in GENERATED and sha(script)==GENERATED[name][0]:
        rules=GENERATED[name][1]
    elif name in REVIEW and sha(script)==REVIEW[name][1]:
        rules=translations()[name][1]
    else:
        return
    lines=script.strip().splitlines()
    creature="Creature" in lines[2].split(":",1)[1].split()
    keys=[v[2:] for v in lines if v.startswith("K:") and ":" not in v[2:]]
    return dict(kind="Modular",event="review165",target="Review:"+name,ops=[["Review",0,0]],
                creature=creature,keys=sorted(keys),trigger=rules.replace(r"\n","\n"),
                lines=lines[1:4 if creature else 3])
