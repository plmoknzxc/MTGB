"""Spell and flashback casts, including token identity, delayed triggers and selectable costs."""
from flashback_payment_checks import pick
from flashback_spells import ADDITIONAL, ALTERNATIVE, MAKERS
from frontier_checks import key
from land_smoke import table, KEYS
from static_smoke import main


def verify(t, name, kind, prior, grave):
    maker = MAKERS["make_" + kind]
    yard = prior["graveyardCards"]
    creatures = sum(c["name"] == "Memnite" for c in yard)
    count = {"cadet":2, "bear":4 if len(yard)-grave >= 7 else 2, "humans":10 if grave else 5,
             "decayed":(creatures+1)//2, "horror":creatures if grave else 2, "cats":2,
             "fire":2, "spirits":2, "glory":sum(c["creature"] for c in prior["battlefield"]),
             "ants":2, "spider":creatures, "rats":creatures}.get(kind, 1)
    size = {"wurm":10 if grave else 6, "cadet":2+(len(yard)-1)//3 if grave else 2,
            "bear":2, "dragon":6, "robot":5 if grave else 3, "decayed":2,
            "storm":sum(c["name"] != "Mana Confluence" for c in yard)+1-grave,
            "horror":2, "fire":2, "otter":1+grave, "spirits":2+grave,
            "ants":3, "vampire":3}.get(kind, 1)
    old = {c["id"] for c in prior["battlefield"]}
    for view in t.frame["views"]:
        a = view["players"][0]
        assert a["life"] == prior["life"] + 2*(kind == "ants")
        assert sum(c["name"] == name for c in a["exileCards"]) == grave
        assert sum(c["name"] == name for c in a["graveyardCards"]) == sum(
            c["name"] == name for c in yard) + (1-2*grave)
        made = [c for c in a["battlefield"] if c["id"] not in old]
        assert len(made) == count > 0, (name, count, len(made))
        for c in made:
            assert c["token"] and c["tokenSourcePrintingKey"] == KEYS[name] and not c["printingKey"]
            assert c["ownerSeat"] == 1 and c["tapped"] == (kind in ("horror", "rats"))
            assert c["currentColors"] == int(maker["colors"])
            assert c["currentRules"] == maker["rules"], c["currentRules"]
            assert (c["power"],c["toughness"]) == (size, {"vampire":1,"spider":2}.get(kind,size))
        if grave and kind in ("spirits","otter"):
            assert all(c["power"] == size for c in a["battlefield"] if c.get("token"))


def check(name, spec, colors):
    from pipeline_smoke import pay
    kind = spec["target"].removeprefix("make_")
    cats, dragon = kind == "cats", kind == "dragon"
    price = spec["cost"].split(":")[0].split()
    second = [m for m in price if m in "WUBRG"] + ["G"]*sum(int(m) for m in price if m.isdigit())
    sample = "Shock" if kind == "storm" else "Memnite"
    land = "Mountain" if cats else "Mana Confluence"
    pool = {name:10, land:50} if cats else {name:12, sample:19, land:29}
    with table(pool, 1, life=100, opponent={"Memnite":60} if dragon else None) as t:
        turn = 1
        if dragon:
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
            for _ in range(2):
                t.choose(next(k for k in t.options if k.startswith("card:")))
                t.forward(lambda: t.seat == 2 and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
            turn = 3
        if kind in ("decayed","horror","rats","spider","storm"):
            for turn in (3,5):
                main(t, turn)
                t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList")
                t.choose(key(next(c for c in t.own["hand"] if c["name"] == sample)))
                t.choose("ok")
            turn += 2
        needed = {"cobble":3,"glory":1}.get(kind,0)
        for _ in range(28):
            main(t,turn)
            if any(c["name"] == land for c in t.own["hand"]):
                t.use("hand",land)
            while sum(c["creature"] for c in t.own["battlefield"]) < needed and any(
                    c["name"] == sample for c in t.own["hand"]):
                t.use("hand", sample)
                main(t,turn)
            if (sum(c["creature"] for c in t.own["battlefield"]) >= needed
                    and sum(c["land"] for c in t.own["battlefield"]) >= (4 if cats else max(len(colors),len(second)))):
                break
            turn += 2
        else:
            raise AssertionError(name)
        for grave, mana in enumerate((colors,second)):
            if grave:
                turn += 2
                main(t,turn)
            if cats:
                for _ in range(2 if grave else 4):
                    t.use("battlefield",land)
            else:
                pay(t,mana)
            prior = t.own
            src = next(c for c in prior["graveyardCards" if grave else "hand"] if c["name"] == name)
            msg = ADDITIONAL.get(spec["target"]) or (ALTERNATIVE.get(spec["cost"]) if grave else None)
            for cancel in ((True,False) if msg else (False,)):
                t.choose(key(src))
                if cats or kind == "cobble":
                    assert t.request["sourceCardId"] == src["id"] and "选择" in t.request["message"]
                    assert t.request["sourceCard"]["zone"] == ("Graveyard" if grave else "Hand")
                    n = 2 if cats else 1
                    t.choose(f"choice:{n}")
                    if msg:
                        available = [c for c in prior["battlefield"] if (c["land"] if cats else c["creature"])]
                        chosen = pick(t,src,available,n,msg,cancel)
                        if cancel:
                            assert t.own == prior and not t.view["stackCount"]
                        else:
                            assert not {key(c) for c in chosen}.intersection(map(key,t.own["battlefield"]))
            for view in t.frame["views"]:
                item, = [x for x in view["stackItems"] if x["kind"] == "spell"]
                assert item["castFrom"] == ("Graveyard" if grave else "Hand")
                assert item["source"]["printingKey"] == KEYS[name] and item["description"] == spec["trigger"]
            main(t,turn)
            verify(t,name,kind,prior,grave)
            if cats or kind == "vampire":
                t.forward(lambda: t.view["stackCount"])
                assert ("放逐" if cats else "牺牲") in t.view["stackItems"][0]["description"]
                t.forward(lambda: not t.view["stackCount"])
                assert not any(c.get("token") for c in t.own["battlefield"])

        if kind in ("dragon","fire","decayed"):
            main(t, turn+2)
            attacker = next(c for c in t.own["battlefield"] if c.get("token"))
            t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputAttack")
            t.choose(f"attack:{attacker['id']}:player:2")
            t.choose("ok")
            if dragon:
                t.forward(lambda: t.request["kind"] == "InputSelectTargets")
                assert "神器" in t.request["message"]
                assert {k for k in t.options if k.startswith("card:")} == set(map(key,t.opp["battlefield"]))
                dest = t.opp["battlefield"][-1]
                t.choose(key(dest))
                t.forward(lambda: t.view["stackCount"])
                for view in t.frame["views"]:
                    item, = view["stackItems"]
                    assert "操控权" in item["description"]
                    assert item["targets"][0]["id"] == dest["id"]
            if kind == "fire":
                t.forward(lambda: t.view["stackCount"])
                assert "振火" in t.view["stackItems"][0]["description"]
                t.forward(lambda: not t.view["stackCount"])
                assert t.own["manaPool"][3] == 1
            t.forward(lambda: t.view["phase"] == "MAIN2")
            assert not any(t.own["manaPool"])
            if dragon:
                assert any(c["id"] == dest["id"] and c["ownerSeat"] == 2 for c in t.own["battlefield"])
            if kind == "decayed":
                assert key(attacker) not in set(map(key,t.own["battlefield"]))
