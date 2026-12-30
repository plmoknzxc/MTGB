"""Additional costs and non-mana flashback under the existing wire protocol."""
from flashback_spells import ADDITIONAL, ALTERNATIVE, TOKENS
from frontier_checks import key
from land_smoke import table, KEYS
from static_smoke import main


def pick(t, src, pool, count, message, cancel):
    request = t.request
    assert request["kind"] == "InputSelectCardsFromList"
    assert request["sourceCardId"] == src["id"] and request["message"].endswith(" · " + message)
    assert request["minCount"] == request["maxCount"] == count
    assert set(t.options) == {"cancel", *map(key, pool)}, (t.options, pool)
    assert len(pool) > count
    chosen = list(reversed(pool))[:count]
    t.choose("ok", reject=True)
    t.choose(key(src), reject=True)
    for card in chosen:
        assert "ok" not in t.options
        t.choose(key(card))
    assert t.request["remainingCount"] == 0 and "ok" in t.options
    t.choose(key(chosen[0]))
    assert t.request["remainingCount"] == 1 and "ok" not in t.options
    t.choose(key(chosen[0]))
    t.choose("cancel" if cancel else "ok")
    return chosen


def check(name, spec, colors, second):
    from pipeline_smoke import pay
    op = spec["target"]
    revive = op == "sac_revive"
    dart = op == "sac_dart"
    exile = op in ("tap_exile", "sac_exile")
    white = op in ("tap_fog", "tap_bird", "tap_exile")
    sample = "Savannah Lions" if white else "Memnite"
    land = "Mountain" if dart else "Mana Confluence"
    pool = {name:10, sample:24, land:26} if not dart else {name:10, land:50}
    with table(pool, 1, life=80, opponent={"Memnite":60} if exile else None) as t:
        turn = 1
        if exile:
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
            for _ in range(2):
                t.choose(next(k for k in t.options if k.startswith("card:")))
                t.forward(lambda: t.seat == 2 and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
            turn = 3
        if revive:
            for turn in [3, 5]:
                main(t, turn)
                t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList")
                t.choose(key(next(c for c in t.own["hand"] if c["name"] == sample)))
                t.choose("ok")
            turn += 2
        needed = {"tap_exile":4, "tap_spirit":4, "tap_bird":2, "tap_fog":2,
                  "sac_revive":3, "sac_exile":3, "sac_draw":3}.get(op, 0)
        for _ in range(27):
            main(t, turn)
            if any(c["name"] == land for c in t.own["hand"]):
                t.use("hand", land)
            for c in t.own["hand"]:
                if c["name"] == sample and sum(d["creature"] for d in t.own["battlefield"]) < needed:
                    if white:
                        if not any(d["name"] == land and not d["tapped"] for d in t.own["battlefield"]):
                            break
                        pay(t, "W")
                    t.use("hand", sample)
                    main(t, turn)
            if (sum(c["creature"] for c in t.own["battlefield"]) >= needed
                    and sum(c["land"] and not c["tapped"] for c in t.own["battlefield"])
                    >= max(len(colors),len(second),2)):
                break
            turn += 2
        else:
            raise AssertionError(name)
        for grave, mana in enumerate((colors, second)):
            if grave:
                turn += 2
                main(t, turn)
            if dart and not grave:
                t.use("battlefield", "Mountain")
            elif mana:
                pay(t, mana)
            before, opp = t.own, t.opp
            zone, origin = ("graveyardCards","Graveyard") if grave else ("hand","Hand")
            src = next(c for c in before[zone] if c["name"] == name)
            target = next(c for c in reversed(before["graveyardCards"]) if c["name"] == sample) if revive else opp["battlefield"][-1] if exile else None
            message = ADDITIONAL.get(op) or (ALTERNATIVE.get(spec["cost"]) if grave else None)
            count = 3 if op in ("tap_spirit","tap_bird","tap_exile","sac_revive") else 1
            if op == "discard_draw":
                pool = [c for c in before["hand"] if c["id"] != src["id"]]
            else:
                pool = [c for c in before["battlefield"] if (c["name"] == land if dart else c["creature"])
                        and (not op.startswith("tap_") or not c["tapped"])]
            chosen = []
            for cancel in ((True, False) if message or target or dart else (False,)):
                t.choose(key(src))
                if target or dart:
                    assert t.request["kind"] == "InputSelectTargets" and t.request["abilityText"] == spec["trigger"]
                    if cancel and not message:
                        t.choose("cancel")
                        assert (before, opp) == (t.own,t.opp)
                        continue
                    t.choose(key(target) if target else "player:2")
                if message:
                    chosen = pick(t,src,pool,count,message,cancel)
                    if cancel:
                        assert (before, opp) == (t.own,t.opp)
            for view in t.frame["views"]:
                item, = view["stackItems"]
                assert item["kind"] == "spell" and item["castFrom"] == origin
                assert item["source"]["printingKey"] == KEYS[name] and item["description"] == spec["trigger"]
                expected = [("card",target["id"])] if target else [("player",2)] if dart else []
                assert [(c["kind"],c["id"]) for c in item["targets"]] == expected
                a = view["players"][0]
                assert a["life"] == before["life"] - (3 if grave and op=="life_squirrel" else 0)
                if message and op != "discard_draw":
                    for card in pool:
                        current = next((c for c in a["battlefield"] if c["id"]==card["id"]),None)
                        if op.startswith("tap_"):
                            assert current["tapped"] == (card in chosen)
                        else:
                            assert (current is None) == (card in chosen)
            if op == "discard_draw":
                assert {key(c) for c in t.own["hand"]} == {key(c) for c in pool if c not in chosen}
            if op=="tap_fog":
                t.forward(lambda: t.request["kind"]=="dialog")
                assert "防止" in t.request["message"]
                assert set(t.options.values()) == set("白蓝黑红绿"[i]+"色" for i in range(5))
                t.choose(next(k for k,v in t.options.items() if v=="红色"))
            main(t,turn)
            for view in t.frame["views"]:
                a,b=view["players"]
                assert sum(c["name"]==name for c in a["exileCards"])==grave
                assert sum(c["name"]==name for c in a["graveyardCards"])==1-grave
                if dart:
                    assert b["life"] == opp["life"]-1
                elif exile:
                    assert target["id"] not in {c["id"] for c in b["battlefield"]}
                    assert len(b["exileCards"]) == grave+1
                elif revive:
                    assert target["id"] not in {c["id"] for c in a["graveyardCards"]}
                    assert len(a["battlefield"]) == len(before["battlefield"])+1-3*grave
                elif op in ("discard_draw","sac_draw"):
                    assert a["handCount"] == before["handCount"] + 1 + grave - (op=="discard_draw")
                    assert a["libraryCount"] == before["libraryCount"]-2
                elif op in TOKENS:
                    tokens=[c for c in a["battlefield"] if c.get("token")]
                    assert len(tokens)==(grave+1)*spec["ops"][0][1], (op,len(tokens))
                    _,_,mask,kind,_,pt=TOKENS[op]
                    assert all(c["name"]==kind+" Token" and c["tokenSourcePrintingKey"] == KEYS[name] and c["currentColors"]==mask and
                               f'{c["power"]}/{c["toughness"]}'==pt for c in tokens),tokens

