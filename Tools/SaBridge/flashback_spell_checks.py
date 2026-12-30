"""Exercise both casts with the original targeting protocol, including rollback."""
from frontier_checks import key
from land_smoke import KEYS, table
from static_smoke import main

PLAYERS = {"drain", "lose", "burn", "missile", "mill", "target_draw"}
PUMPS = {"double", "ground", "flying", "trample", "haste", "buff"}
MOVE = {"bounce", "rescue", "bounce_permanent", "top"}


AREA = {"gale", "spray", "temblor", "peace", "rally_own", "rally_attacking"}
YARD = {"purge", "retrieve_spell", "retrieve_creature", "retrieve_any", "revive",
        "revive_small", "revive_final"}


def check_stack(t, name, spec, origin, target=None):
    for view in t.frame["views"]:
        item, = view["stackItems"]
        assert item["kind"] == "spell" and item["castFrom"] == origin
        assert item["source"]["printingKey"] == KEYS[name] and item["description"] == spec["trigger"]
        if target is None:
            assert not item["targets"]
        else:
            dest, = item["targets"]
            assert dest["kind"] == "card" and dest["zone"] == "Graveyard"
            assert dest["id"] == target["id"] and dest["ownerSeat"] == target["ownerSeat"]
            assert dest["card"]["printingKey"] == target["printingKey"]


def check_yard(t, name, spec, sample, source, repeat):
    op = spec["target"]
    origin = "Graveyard" if repeat else "Hand"
    before = t.own
    matches = [c for c in before["graveyardCards"] if c["name"] == sample]
    assert len(matches) == 2 - repeat
    other = t.opp["graveyardCards"] if op == "purge" else []
    target = other[0] if repeat and op == "purge" else matches[-1]
    for cancel in (True, False):
        t.choose(key(source))
        req = t.request
        assert req["kind"] == "InputSelectTargets" and req["abilityKind"] == "spell"
        assert req["sourceCardId"] == source["id"] and req["sourceCard"]["zone"] == origin
        assert req["abilityText"] == spec["trigger"]
        assert {o["id"]:o["card"]["id"] for o in req["options"] if o["id"] != "cancel"} == {
            key(c):c["id"] for c in matches + other}
        t.choose(key(source), reject=True)
        if cancel:
            t.choose("cancel")
            assert t.own == before and not t.view["stackCount"]
        else:
            t.choose(key(target))
    check_stack(t, name, spec, origin, target)
    prior = t.own
    t.forward(lambda: not t.view["stackCount"])
    for view in t.frame["views"]:
        a = view["players"][0]
        assert [c["id"] for c in a["graveyardCards"] if c["name"] == sample] == [
            c["id"] for c in matches if c["id"] != target["id"]]
        if op == "purge":
            assert sum(c["name"] == sample for c in a["exileCards"]) == 1
            b = view["players"][1]
            assert [c["id"] for c in b["graveyardCards"]] == [
                c["id"] for c in other if c["id"] != target["id"]]
            assert [c["printingKey"] for c in b["exileCards"]] == ([target["printingKey"]] if repeat else [])
        elif op.startswith("retrieve_"):
            assert a["handCount"] == prior["handCount"] + 1
        else:
            revived, = [c for c in a["battlefield"] if c["id"] not in {old["id"] for old in prior["battlefield"]}]
            assert revived["printingKey"] == KEYS[sample] and revived["summoningSick"]
            assert revived["power"] == revived["toughness"] == 1 + (op == "revive_small")
            if op != "revive":
                counter, = revived["counters"]
                expected = ("P1P1", "+1/+1") if op == "revive_small" else ("FINALITY", "终命")
                assert (counter["kind"], counter["label"]) == expected and counter["count"] == 1
    if op.startswith("retrieve_"):
        new, = [c for c in t.own["hand"] if c["id"] not in {old["id"] for old in prior["hand"]}]
        assert new["printingKey"] == KEYS[sample]


def check_area(t, name, spec, sample, source, repeat):
    op = spec["target"]
    before = t.own
    opponent = t.opp
    helper = next(c for c in before["battlefield"] if c["name"] == sample)
    t.choose(key(source))
    check_stack(t, name, spec, "Graveyard" if repeat else "Hand")
    t.forward(lambda: not t.view["stackCount"])
    _, damage, players = spec["ops"][0]
    for view in t.frame["views"]:
        a, b = view["players"]
        assert a["life"] == before["life"] - players and b["life"] == opponent["life"] - players
        if op in ("temblor", "spray"):
            assert not any(c["id"] == helper["id"] for c in a["battlefield"])
            assert sum(c["name"] == sample for c in a["graveyardCards"]) == 1+repeat
        else:
            creature, = [c for c in a["battlefield"] if c["id"] == helper["id"]]
            if op == "gale":
                assert creature["damage"] == damage
            else:
                assert creature["attacking"] and creature["power"] == (1 if op == "peace" else 3)
    if op in ("peace", "rally_own", "rally_attacking"):
        t.forward(lambda: t.view["phase"] == "MAIN2")
        assert t.opp["life"] == opponent["life"] - (0 if op == "peace" else 3)


def check_group(name, spec, colors, second):
    from pipeline_smoke import pay
    land = "Mana Confluence"
    op = spec["target"]
    yard = op in YARD
    attack = op in ("peace", "rally_own", "rally_attacking")
    sample = "Shock" if op == "retrieve_spell" else "Ornithopter" if op == "gale" else "Memnite"
    with table({name:12, sample:19, land:29}, 1, life=60) as t:
        if yard:
            for turn in (3, 5):
                main(t, turn)
                t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList")
                t.choose(key(next(c for c in t.own["hand"] if c["name"] == sample)))
                t.choose("ok")
        for i in range(max(len(colors), len(second), 3)):
            turn = (7 if yard else 1) + 2*i
            main(t, turn)
            t.use("hand", land)
        for repeat, mana in enumerate((colors, second)):
            if repeat:
                turn += 2
                main(t, turn)
            if not yard and not any(c["name"] == sample for c in t.own["battlefield"]):
                t.use("hand", sample)
                main(t, turn)
            if attack:
                if not repeat:
                    turn += 2
                    main(t, turn)
                attacker = next(c for c in t.own["battlefield"] if c["name"] == sample)
                t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputAttack")
                t.choose(f"attack:{attacker['id']}:player:2")
                t.choose("ok")
                t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputPassPriority")
            pay(t, mana)
            source = next(c for c in t.own["graveyardCards" if repeat else "hand"] if c["name"] == name)
            (check_yard if yard else check_area)(t, name, spec, sample, source, repeat)
            for view in t.frame["views"]:
                a = view["players"][0]
                assert sum(c["name"] == name for c in a["exileCards"]) == repeat
                assert sum(c["name"] == name for c in a["graveyardCards"]) == 1-repeat


def check(name, spec, colors):
    from pipeline_smoke import pay
    op = spec["target"]
    _, x, y = spec["ops"][0]
    from flashback_spells import ALTERNATIVE, ADDITIONAL, TOKENS
    if op.startswith("make_"):
        from flashback_token_checks import check as check_token
        return check_token(name, spec, colors)
    price = [] if spec["cost"] in ALTERNATIVE else spec["cost"].partition(":")[0].removesuffix(" PayLife<3>").split()
    second = [m for m in price if not m.isdigit()] + ["G"] * sum(int(m) for m in price if m.isdigit())
    if op.startswith("copy_"):
        from flashback_copy_checks import check as check_copy
        return check_copy(name, spec, colors, ["R","G"] if op == "copy_kindle" else second)
    if op.startswith("battle_"):
        from flashback_battle_checks import check as check_battle
        return check_battle(name, spec, colors, second)
    if op.startswith("library_"):
        from flashback_library_checks import check as check_library
        return check_library(name,spec,colors,second)
    if op in ADDITIONAL or op in TOKENS or spec["cost"] in ALTERNATIVE:
        from flashback_payment_checks import check as check_payment
        return check_payment(name, spec, colors, second)
    if op in AREA or op in YARD:
        return check_group(name, spec, colors, second)
    land = "Mana Confluence"
    enchant = op in ("enchantment", "artifact_or_enchantment")
    helper = "Seal of Fire" if enchant else "Ornithopter" if op == "ground" else "Memnite"
    life = op in ("yard_life", "card_life", "creature_life")
    loot = op in ("loot", "rummage")
    targeted = not (life or loot or op in ("draw", "mill_both"))
    pool = {name: 12, helper: 19, land: 29} if life else {name: 10, helper: 10, land: 40}
    with table(pool, 1, life=100) as t:
        turn = 1
        if life and op != "creature_life":
            for turn in (3, 5):
                main(t, turn)
                t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList")
                t.choose(key(next(c for c in t.own["hand"] if c["name"] == helper)))
                t.choose("ok")
            turn += 2
        for i in range(max(len(colors), len(second), 4) + int(enchant)):
            if i:
                turn += 2
            main(t, turn)
            while not any(c["name"] == land for c in t.own["hand"]):
                assert turn < 61
                turn += 2
                main(t, turn)
            t.use("hand", land)
        for repeat, (zone, origin, mana) in enumerate((
                ("hand", "Hand", colors), ("graveyardCards", "Graveyard", second))):
            if repeat:
                turn += 2
                main(t, turn)
                if op == "land":
                    t.use("hand", land)
            if (targeted and op not in PLAYERS and op != "land") or op == "creature_life":
                if not any(c["name"] == helper for c in t.own["battlefield"]):
                    if enchant:
                        pay(t, "R")
                    t.use("hand", helper)
                    main(t, turn)
            pay(t, mana)
            before, opp = t.own, t.opp
            source = next(c for c in before[zone] if c["name"] == name)
            target = None
            if targeted:
                if op in PLAYERS:
                    option = "player:2"
                else:
                    target = next(c for c in before["battlefield"] if c["name"] == (land if op == "land" else helper))
                    option = key(target)
                for cancel in (True, False):
                    t.choose(key(source))
                    req = t.request
                    assert req["kind"] == "InputSelectTargets" and option in t.options, (name, t.options)
                    assert req["abilityKind"] == "spell" and req["abilityText"] == spec["trigger"]
                    assert req["sourceCard"]["zone"] == origin and req["sourceCardId"] == source["id"]
                    assert req["sourceCard"]["printingKey"] == KEYS[name]
                    if op == "lose":
                        assert "player:1" not in t.options
                    if cancel:
                        t.choose("cancel")
                        assert before == t.own and opp == t.opp
                    else:
                        t.choose(option)
            else:
                t.choose(key(source))
            for view in t.frame["views"]:
                spent = 3 if repeat and "PayLife" in spec["cost"] else 0
                assert view["players"][0]["life"] == before["life"] - spent
                item, = view["stackItems"]
                assert item["kind"] == "spell" and item["castFrom"] == origin
                assert item["source"]["printingKey"] == KEYS[name] and item["description"] == spec["trigger"]
                expected = [] if not targeted else [("card", target["id"])] if target else [("player", 2)]
                assert [(o["kind"], o["id"]) for o in item["targets"]] == expected
            if op == "loot":
                t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
                assert t.request["minCount"] == t.request["maxCount"] == 2
                assert t.own["handCount"] == before["handCount"]+1+repeat
                prior = t.own["hand"]
                keep = next(c for c in prior if c["name"] != name)
                drop = [c for c in prior if c["id"] != keep["id"]][-2:]
                t.choose(key(drop[1]))
                assert "ok" not in t.options
                t.choose(key(drop[0]))
                t.choose("ok")
            main(t, turn)
            if op == "loot":
                assert all(c["id"] not in {d["id"] for d in drop} for c in t.own["hand"])
                assert keep["id"] in {c["id"] for c in t.own["hand"]}
            for view in t.frame["views"]:
                a, b = view["players"]
                assert sum(c["name"] == name for c in a["exileCards"]) == repeat
                if op != "mill_both" and not loot:
                    # Cleanup can put other copies into the graveyard before we reach twelve mana.
                    original = sum(c["name"] == name for c in before["graveyardCards"])
                    assert sum(c["name"] == name for c in a["graveyardCards"]) == original + 1 - 2*repeat
                    if repeat:
                        assert source["id"] not in {c["id"] for c in a["graveyardCards"]}
                if loot:
                    assert a["life"] == before["life"] + y
                    assert a["handCount"] == before["handCount"] + 1 + repeat - x
                    assert a["libraryCount"] == before["libraryCount"] - 2
                    assert len(a["graveyardCards"]) == len(before["graveyardCards"]) + x + 1 - 2*repeat
                elif life:
                    if op == "creature_life":
                        count = sum(c["creature"] for c in before["battlefield"])
                    else:
                        count = sum(c["id"] != source["id"] and (op == "card_life" or c["name"] == helper)
                                    for c in before["graveyardCards"])
                    assert count > 0 and a["life"] == before["life"] + x * count
                elif op in ("courage", "savagery"):
                    card, = [c for c in a["battlefield"] if c["id"] == target["id"]]
                    bonus = y if repeat else x
                    assert card["power"] == target["power"] + bonus and card["toughness"] == target["toughness"] + bonus
                    assert card["counters"] == [{"kind":"P1P1","label":"+1/+1","count":card["power"]-1}]
                    assert ("VIGILANCE" in card["keywords"]) == (op == "courage")
                    assert "VIGILANCE" not in target["keywords"]
                elif op in ("lose", "burn", "missile", "drain"):
                    assert b["life"] == opp["life"] - x
                    if op == "drain":
                        assert a["life"] == before["life"] + y
                elif op in ("mill", "mill_both"):
                    assert b["libraryCount"] == opp["libraryCount"] - x
                    assert a["libraryCount"] == before["libraryCount"] - (x if op == "mill_both" else 0)
                elif op == "target_draw":
                    assert b["libraryCount"] == opp["libraryCount"] - x
                    assert b["handCount"] == opp["handCount"] + x
                elif op == "draw":
                    assert a["handCount"] == before["handCount"] + repeat
                elif op in PUMPS:
                    card = next(c for c in a["battlefield"] if c["id"] == target["id"])
                    assert card["power"] == (2 if op == "double" else target["power"]+x)
                    assert card["toughness"] == target["toughness"]+y
                    if op in ("trample", "haste", "flying"):
                        assert op.upper() in card["keywords"]
                    if op == "ground":
                        assert "FLYING" not in card["keywords"]
                else:
                    assert not any(c["id"] == target["id"] for c in a["battlefield"])
                    if op == "top":
                        assert a["libraryCount"] == before["libraryCount"] + 1
                    elif op in MOVE:
                        assert a["handCount"] == before["handCount"] + repeat
                    else:
                        count = lambda p: sum(c["name"] == target["name"] for c in p["graveyardCards"])
                        assert count(a) == count(before)+1
