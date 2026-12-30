"""Cross every admitted Scavenge source with every Unearth target in one combat."""
import json
import os
from itertools import product
from pathlib import Path

from auto_family import APPROVED
from batch76_smoke import fuel_symbols
from evasion_smoke import second, play_other
from land_smoke import table
from pipeline_smoke import pay
from static_smoke import main, permanent


def duel(specs, source, target):
    def cost(n):
        return fuel_symbols(specs[n]["graveAbility"].split(":")[1])

    def power(n):
        return int(specs[n]["lines"][2][3:].split("/")[0])

    with table({source:12, target:12, "Mana Confluence":36}, 1, life=40) as t:
        for n in (source, target):
            t.forward(lambda: t.seat==1 and t.request["kind"]=="InputSelectCardsFromList" and "ok" not in t.options)
            t.use("hand", n)
            t.choose("ok")
        count = len(cost(source)) + len(cost(target))
        for i in range(count):
            main(t, 7+2*i)
            t.use("hand","Mana Confluence")
        turn = 7+2*max(0, count-1)
        main(t, turn)
        pay(t, cost(target))
        t.use("graveyardCards", target)
        main(t, turn)
        pay(t, cost(source))
        t.use("graveyardCards", source)
        t.use("battlefield", target)
        main(t, turn)
        expected = power(source)+power(target)
        assert permanent(t.own, target)["power"] == expected
        t.forward(lambda: t.request["kind"]=="InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        t.forward(lambda: t.view["phase"]=="MAIN2")
        assert t.opp["life"] == 40-expected
        t.forward(lambda: t.view["turn"]>turn)
        for view in t.frame["views"]:
            owner = view["players"][0]
            assert {c["name"] for c in owner["exileCards"]} == {source,target}
            assert not any(c["name"]==target for c in owner["battlefield"])


def exile_in_response(name, spec):
    # Scavenge already paid the exile cost. Unearth needs the same card
    # to still be in the graveyard when the ability resolves.
    crypt = "Tormod's Crypt"
    counters = spec["graveAbility"].startswith("Scavenge:")
    colors = fuel_symbols(spec["graveAbility"].split(":")[1])
    with table({name:12, "Memnite":12, "Mana Confluence":36}, 1, life=40, opponent={crypt:60}) as t:
        second(t)
        play_other(t, crypt)
        t.forward(lambda: t.seat==1 and t.request["kind"]=="InputSelectCardsFromList")
        t.use("hand",name)
        main(t,5)
        t.use("hand","Memnite")
        turn = 5
        for i in range(len(colors)):
            turn = 5+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        main(t,turn)
        pay(t,colors)
        t.use("graveyardCards",name)
        if counters:
            t.use("battlefield","Memnite")
        t.forward(lambda: t.seat==2)
        t.choose("card:"+str(permanent(t.opp,crypt)["id"]))
        t.choose("player:1")
        assert t.view["stackCount"] == 2
        main(t,turn)
        expected = 1 + (int(spec["lines"][2][3:].split("/")[0]) if counters else 0)
        assert permanent(t.own,"Memnite")["power"] == expected
        assert [c["name"] for c in t.own["exileCards"]] == [name]
        assert not any(c["name"]==name for c in t.own["battlefield"])
        t.forward(lambda:t.view["turn"]>turn or t.view["stackCount"])
        assert not t.view["stackCount"]


if __name__=="__main__":
    specs = json.loads(Path(os.environ.get("MTGB_SA_TRIAL", APPROVED)).read_bytes())["checks"]
    groups = [[n for n,s in specs.items() if s.get("graveAbility","").startswith(kind)]
              for kind in ("Scavenge:", "Unearth:")]
    assert all(groups)
    for group in groups:
        for name in group:
            exile_in_response(name,specs[name])
            print("RESPONSE", name, flush=True)
    for pair in product(*groups):
        duel(specs, *pair)
        print("PASS", *pair, flush=True)
