"""Play a second-seat bounce against all reviewed team effects, including shroud and ward."""
import json
import os
from pathlib import Path

from auto_family import APPROVED
from equipment_smoke import key
from static_smoke import main, permanent
from pipeline_smoke import pay
from land_smoke import table


def verify(name,spec):
    cost = spec["lines"][0].split(":")[1].split()
    colors = [s for s in cost if not s.isdigit()] + ["G"] * (int(cost[0]) if cost[0].isdigit() else 0)
    opponent = {"Ornithopter": 12, "Boomerang":12, "Island":36}
    with table({name:12,"Ornithopter":4, "Mana Confluence":44}, 1, life=40, opponent=opponent) as t:
        def play_other(card):
            hand = t.frame["views"][1]["players"][1]["hand"]
            t.choose(key(next(c for c in hand if c["name"] == card)))

        def other_main(turn):
            t.forward(lambda: t.view["turn"] == turn and t.view["phase"] == "MAIN1"
                      and t.seat == 2 and not t.view["stackCount"])

        for i in range(max(2,len(colors))):
            turn = 1 + 2*i
            main(t,turn)
            if i < len(colors):
                t.use("hand","Mana Confluence")
            if i == 0:
                t.use("hand","Ornithopter")
            other_main(turn+1)
            if i < 2:
                play_other("Island")
            if i == 0:
                play_other("Ornithopter")
        main(t,turn+2)
        before = [[permanent(p,"Ornithopter") for p in v["players"]] for v in t.frame["views"]]
        pay(t,colors)
        t.use("hand",name)
        main(t,turn+2)
        for v in t.frame["views"]:
            for i,p in enumerate(v["players"]):
                host = permanent(p,"Ornithopter")
                hit = spec["scope"] == "all" or (spec["scope"] == "own") == (i==0)
                if hit and spec["selector"] in {"Machine","Artifact","Artifact,Enchantment","Historic","Flying","Creature","Untapped","AirIsland"}:
                    dp,dt = spec["change"]
                    if spec["effect"] == "Humility":
                        dp,dt = 1,-1
                    assert (host["power"],host["toughness"]) == (dp,2+dt)
                else:
                    assert host == before[0][i]
        other_main(turn+3)
        src = permanent(t.own,name)
        play_other("Boomerang")
        if name == "Crystalline Sliver":
            assert key(src) not in t.options
            t.choose(key(src),reject=True)
            t.choose("cancel")
            assert permanent(t.own,name)["id"] == src["id"]
            return
        t.choose(key(src))
        if spec["effect"] == "WardLife":
            t.forward(lambda: "yes" in t.options)
            t.choose("yes")
        other_main(turn+3)
        assert not any(c["name"] == name for c in t.own["battlefield"])
        assert name in [c["name"] for c in t.own["hand"]]
        for view,original in zip(t.frame["views"],before):
            for player,old in zip(view["players"],original):
                new = permanent(player,"Ornithopter")
                assert old == new, {k:(old.get(k),new.get(k)) for k in old.keys()|new.keys() if old.get(k)!=new.get(k)}


if __name__ == "__main__":
    checks = json.loads(Path(os.environ.get("MTGB_SA_TRIAL", APPROVED)).read_bytes())["checks"]
    selected = [n for n, spec in checks.items() if spec["kind"] == "StaticScope" and spec["scope"] != "self"]
    assert selected
    for name in selected:
        try:
            verify(name, checks[name])
        except Exception as error:
            raise AssertionError(name) from error
    print("PASS opposing bounce or shroud", len(selected))
