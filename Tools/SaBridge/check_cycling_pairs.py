"""Run the bot with only one eligible land type, then with neither type."""
import json
import os
from pathlib import Path
from land_smoke import table

LANDS = dict(Mountain="山脉", Forest="树林", Plains="平原", Swamp="沼泽", Island="海岛")


def check(name, land, expected):
    with table({"Island":60}, 1, opponent={name:15, land:45}, ai=True) as t:
        t.forward(lambda: t.view["turn"] >= 5 or t.view["stackCount"] > 0)
        if not expected:
            assert not t.view["stackCount"] and not t.opp["graveyard"], (name,land)
            return
        item, = t.view["stackItems"]
        assert item["source"]["name"] == name and LANDS[land] in item["description"], (name,land,item["description"])
        t.forward(lambda: t.request["kind"] == "RevealCards")
        shown, = t.request["previewCards"]
        assert shown["name"] == land and t.opp["graveyard"] == [name]
        t.choose("confirm-cards")
        assert not t.opp["hand"]


if __name__ == "__main__":
    path = Path(os.environ.get("MTGB_SA_TRIAL", Path(__file__).with_name("approved_keywords.json")))
    pairs = {n:s["landcycle"] for n,s in json.loads(path.read_bytes())["checks"].items()
             if len(s.get("landcycle", [])) == 2}
    assert len(pairs) >= 5
    for name, actions in pairs.items():
        types = [land for land, cost in actions]
        for land in types:
            check(name,land,True)
        check(name,next(land for land in LANDS if land not in types),False)
    print("PASS dual cycling bot decisions", len(pairs)*3)
