"""Run a second-seat Disenchant against every reviewed creature Aura."""
import json
import os
from pathlib import Path

from auto_family import APPROVED
from creature_aura import CASES
from equipment_smoke import key
from land_smoke import table
from pipeline_smoke import pay
from static_smoke import main, permanent


def verify(name, spec):
    cost = spec["lines"][0].split(":")[1].split()
    colors = [s for s in cost if not s.isdigit()] + ["G"] * (int(cost[0]) if cost[0].isdigit() else 0)
    opponent = {"Ornithopter": 12, "Disenchant": 12, "Plains": 36}
    with table({name: 12, "Mana Confluence": 48}, 1, life=40, opponent=opponent) as t:
        def play_other(card):
            hand = t.frame["views"][1]["players"][1]["hand"]
            t.choose(key(next(c for c in hand if c["name"] == card)))

        def other_main(turn):
            t.forward(lambda: t.view["turn"] == turn and t.view["phase"] == "MAIN1"
                      and t.seat == 2 and not t.view["stackCount"])

        for i in range(max(2, len(colors))):
            turn = 1 + 2*i
            main(t, turn)
            if i < len(colors):
                t.use("hand", "Mana Confluence")
            other_main(turn + 1)
            if i < 2:
                play_other("Plains")
            if i == 0:
                play_other("Ornithopter")
        main(t, turn + 2)
        host = permanent(t.opp, "Ornithopter")
        pay(t, colors)
        t.use("hand", name)
        t.choose(key(host))
        main(t, turn + 2)
        if not spec["base"] and spec["toughness"] <= -2:
            assert name in t.own["graveyard"] and "Ornithopter" in t.opp["graveyard"], name
            return
        steal = CASES[name]["mode"] == "steal"
        for view in t.frame["views"]:
            field = view["players"][0 if steal else 1]["battlefield"]
            enchanted, = [c for c in field if c["id"] == host["id"]]
            assert enchanted["ownerSeat"] == 2, name
        other_main(turn + 3)
        aura = permanent(t.own, name)
        play_other("Disenchant")
        if t.request["kind"] == "InputSelectTargets":
            t.choose(key(aura))
        other_main(turn + 3)
        assert name in t.own["graveyard"], name
        # Changing controllers again resets the continuous-control clock.
        expected = dict(host, summoningSick=steal)
        for view in t.frame["views"]:
            assert permanent(view["players"][1], "Ornithopter") == expected, name


if __name__ == "__main__":
    checks = json.loads(Path(os.environ.get("MTGB_SA_TRIAL", APPROVED)).read_bytes())["checks"]
    selected = [name for name, spec in checks.items() if spec["kind"] == "CreatureAura"]
    assert selected
    for name in selected:
        verify(name, checks[name])
    print("PASS opposing Aura and removal", len(selected))
