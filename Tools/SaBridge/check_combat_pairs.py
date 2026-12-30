"""Exercise all two-card attacks in the combat trigger family, including duplicate sources."""
import json
import os
from collections import Counter
from itertools import combinations_with_replacement
from pathlib import Path

from auto_family import APPROVED
from delve_smoke import submit
from land_smoke import table
from pipeline_smoke import pay
from static_smoke import main


def cost(spec):
    symbols = spec["lines"][0].removeprefix("ManaCost:").split()
    return [s for s in symbols if not s.isdigit()] + ["G"] * (int(symbols[0]) if symbols[0].isdigit() else 0)


def duel(specs, pair, reverse):
    names = sorted(pair, key=lambda n: len(cost(specs[n])))
    lands = max(len(cost(specs[n])) for n in names)
    pool = dict(Counter(names * 12))
    pool["Mana Confluence"] = 36
    with table(pool, 1, life=40) as t:
        for i in range(lands):
            main(t, 1 + 2*i)
            t.use("hand", "Mana Confluence")
        for i, name in enumerate(names):
            main(t, 2*lands - 1 + 2*i)
            pay(t, cost(specs[name]))
            t.use("hand", name)
        main(t, 2*lands + 3)
        group = [c for c in t.own["battlefield"] if c["name"] in pair]
        assert Counter(c["name"] for c in group) == Counter(pair)
        power = [c["power"] for c in group]
        abilities = [specs[c["name"]]["combatTrigger"] for c in group]
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        # Training compares power at declaration, before any attack triggers resolve.
        # Mana Confluence puts us below the opponent's life total. No blockers here.
        texts = {}
        loss = 0
        for i, card in enumerate(group):
            kind = abilities[i]
            train = kind == "Training" and power[i] < power[1-i]
            if train or kind in ("Battle cry", "Dethrone", "Melee"):
                texts[card["id"]] = specs[card["name"]]["trigger"]
            attack = power[i] + (abilities[1-i] == "Battle cry") + (train or kind in ("Dethrone", "Melee"))
            loss += attack * (2 if "DOUBLE_STRIKE" in card["keywords"] else 1)
        order = list(texts)
        if len(texts) == 2:
            assert t.request["kind"] == "OrderAbilities" and t.seat == 1
            choices = [o["ability"] for o in t.request["options"] if "ability" in o]
            assert {c["source"]["id"]: c["description"] for c in choices} == texts, pair
            ids = {c["source"]["id"]: c["id"] for c in choices}
            if reverse:
                order.reverse()
            submit(t, [ids[source] for source in order])
        for view in t.frame["views"]:
            actual = [(item["source"]["id"], item["description"]) for item in view["stackItems"]]
            assert actual == [(source, texts[source]) for source in order], (pair, actual)
        t.forward(lambda: t.view["phase"] == "MAIN2")
        assert t.opp["life"] == 40 - loss, (pair, loss, t.opp["life"])
        return len(texts)


if __name__ == "__main__":
    trial = json.loads(Path(os.environ.get("MTGB_SA_TRIAL", APPROVED)).read_bytes())
    specs = {k: s for k, s in trial["checks"].items() if s.get("combatTrigger")}
    assert specs
    for pair in combinations_with_replacement(specs, 2):
        count = duel(specs, pair, False)
        if count == 2:
            duel(specs, pair, True)
        print("PASS", count, *pair, flush=True)
