"""Run with MTGB_SA_TRIAL and MTGB_SA_WORKER for the promoted or trial catalog."""
import json
import os
from pathlib import Path

from frontier_checks import key
from land_smoke import table
from pipeline_smoke import pay
from static_smoke import main


def empty(name, spec):
    # Seat two goes first. No creatures on either side. The only legal
    # targets of the two-permanent spell are the mana sources themselves.
    land = "Mana Confluence"
    op = spec["target"]
    pair = op == "battle_temporal"
    with table({name: 12, land: 48}, 2, life=80) as t:
        for i in range(6):
            main(t, 1+2*i)
            t.use("hand", land)
        for j, price in enumerate((spec["lines"][0][9:], spec["cost"])):
            main(t, 11+2*j)
            pay(t, [c for s in price.split() for c in (["G"]*int(s) if s.isdecimal() else [s])])
            zone = "graveyardCards" if j else "hand"
            src = next(c for c in t.own[zone] if c["name"] == name)
            if op == "battle_predict":
                t.choose(key(src), reject=True)
                assert not t.view["stackCount"]
                return
            t.choose(key(src))
            assert t.request["minCount"] == 2*pair and t.request["maxCount"] == 2
            ids = [c["id"] for c in t.own["battlefield"][:2]] if pair else []
            if pair:
                for k in ids:
                    t.choose("ok", reject=True)
                    t.choose("card:"+str(k))
            else:
                assert set(t.options) == {"ok", "cancel"}
            t.choose("ok")
            for view in t.frame["views"]:
                item, = view["stackItems"]
                assert item["castFrom"] == ("Graveyard" if j else "Hand")
                assert sorted(x["id"] for x in item["targets"]) == sorted(ids)
            t.forward(lambda: not t.view["stackCount"])
            if pair:
                assert len(t.own["battlefield"]) == 4
                t.forward(lambda: t.view["stackCount"] == 1)
                t.forward(lambda: not t.view["stackCount"])
                assert not set(ids).intersection(c["id"] for c in t.own["battlefield"])
            assert len(t.own["battlefield"]) == 6
            assert sum(c["name"] == name for c in t.own["exileCards"]) == j
            assert sum(c["name"] == name for c in t.own["graveyardCards"]) == 1-j


if __name__ == "__main__":
    trial = json.loads(Path(os.environ["MTGB_SA_TRIAL"]).read_bytes())
    for label in ("predict", "winter", "clutches", "dread", "travel", "abandon", "temporal"):
        n, = [n for n, s in trial["checks"].items() if s.get("target") == "battle_"+label]
        empty(n, trial["checks"][n])
        print("PASS", n)

