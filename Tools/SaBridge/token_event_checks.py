"""Exercise actual token creation and visible source identities in both seat views."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from frontier_checks import key, until
from evasion_smoke import play_other
from token_events import CASES


def destroy(t, name, own_turn=False):
    for i in range(3):
        until(t, lambda: t.seat == 2 and t.view["turn"] % 2 == 0 and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
        play_other(t, "Swamp")
        if i < 2:
            until(t, lambda: t.seat == 1 and t.view["phase"] == "MAIN1" and t.view["turn"] % 2 == 1)
    if own_turn:
        until(t, lambda: t.seat == 2 and t.view["turn"] % 2 == 1 and t.view["phase"] == "MAIN1")
    play_other(t, "Murder")
    t.choose(key(permanent(t.own, name)))


def check(name, spec, colors):
    from pipeline_smoke import pay
    kind = spec["target"]
    if kind == "flashback":
        import flashback_checks
        return flashback_checks.check(name, spec, colors)
    if kind.startswith("child_"):
        import child_token_checks
        return child_token_checks.check(name, spec, [x[0] for x in colors])
    if kind.startswith("spend_"):
        import spend_token_checks
        return spend_token_checks.check(name, spec, [x[0] for x in colors])
    if kind.startswith("unit_"):
        import unit_token_checks
        return unit_token_checks.check(name, spec, [x[0] for x in colors])
    if kind.startswith("action_"):
        import artifact_action_checks
        return artifact_action_checks.check(name, spec, [x[0] for x in colors])
    if kind.startswith("limit_"):
        import limit_token_checks
        return limit_token_checks.check(name, spec, [x[0] for x in colors])
    if CASES[name]["key"].startswith("c_a_"):
        import resource_token_checks
        return resource_token_checks.check(name, spec, colors)
    if kind.startswith("payment_"):
        import payment_token_checks
        return payment_token_checks.check(name, spec, [x[0] for x in colors])
    if kind.startswith("offspring_"):
        import offspring_token_checks
        return offspring_token_checks.check(name, spec, [x[0] for x in colors])
    if kind.startswith("quantity_"):
        import quantity_token_checks
        return quantity_token_checks.check(name, spec)
    if kind.startswith("trigger_"):
        import trigger_token_checks
        return trigger_token_checks.check(name, spec, [x[0] for x in colors])
    if kind.startswith("phase_"):
        import phase_token_checks
        return phase_token_checks.check(name, spec, [x[0] for x in colors])
    if kind.startswith("zone_"):
        import zone_token_checks
        return zone_token_checks.check(name, spec, [x[0] for x in colors])
    if kind.startswith("combat_"):
        import combat_token_checks
        return combat_token_checks.check(name, spec, colors)
    if kind.startswith("count_"):
        return check_counted(name, spec, colors)
    colors = [x.strip("2")[0] for x in colors]
    cost = spec["cost"].split()
    mana = [x[0] for x in cost if not x.isdigit() and "<" not in x and x != "T"]
    mana += ["G"] * sum(int(x) for x in cost if x.isdigit())
    helper, price = {
        "Etherium Spinner": ("Hill Giant", "RGGG"),
        "Hero of Precinct One": ("Watchwolf", "WG"),
        "Rite of the Dragoncaller": ("Shock", "R"),
        "Whispering Wizard": ("Shock", "R"),
        "Clarion Spirit": ("Ornithopter", ""),
    }.get(name, ("Universal Automaton", "G") if kind in ("elf", "zombie", "own_cast") else ("Memnite", ""))
    if name == "Efficient Construction":
        helper, price = "Memnite", ""
    if kind == "hit":
        helper, price = "Shock", "R"
    with table({name: 12, helper: 4, "Mana Confluence": 44}, 1, life=100,
               opponent={"Swamp": 30, "Murder": 30}) as t:
        total = max(len(colors), len(mana), len(price))
        if kind in ("elf", "attack_entry", "lose", "zombie", "other"):
            total = max(2, total)
        for i in range(total):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if not i and kind in ("elf", "attack_entry", "lose", "zombie", "other"):
                pay(t, price)
                t.use("hand", helper)
                main(t, turn)
        if kind == "attack_entry":
            until(t, lambda: t.request["kind"] == "InputAttack" and t.seat == 1)
            t.choose(f"attack:{permanent(t.own,helper)['id']}:player:2")
            t.choose("ok")
            until(t, lambda: t.view["phase"] == "MAIN2" and t.seat == 1)
        pay(t, colors)
        t.use("hand", name)
        assert any(item["source"]["printingKey"] == KEYS[name] for item in t.view["stackItems"])
        if cost or kind in ("die", "lose", "other", "zombie", "hit", "own_cast", "other_artifact"):
            main(t, turn)
            if kind in ("die", "lose", "other", "zombie", "grave"):
                destroy(t, name if kind in ("die", "grave") else helper)
                turn += 4
            if cost or kind in ("hit", "own_cast", "other_artifact"):
                if name != "Clarion Spirit":
                    main(t, turn+2)
                if cost:
                    pay(t, mana)
                    t.use("graveyardCards" if kind == "grave" else "battlefield", name)
                else:
                    pay(t, price)
                    t.use("hand", helper)
                    if helper == "Shock":
                        t.choose(key(permanent(t.own, name)) if kind=="hit" else "player:2")
        event = "ability" if cost else "spell" if kind in ("spell", "brood") else "trigger"
        def on_stack():
            return any(it["source"]["name"] == name and it["kind"] == event for it in t.view["stackItems"])
        until(t, on_stack)
        for view in t.frame["views"]:
            obj = next(it for it in view["stackItems"] if it["kind"] == event and it["source"]["name"] == name)
            assert obj["source"]["printingKey"] == KEYS[name]
            assert obj["description"] == spec["trigger"], obj["description"]
            assert not any(c.get("token") for c in view["players"][0]["battlefield"])
        until(t, lambda: not on_stack())
        _, amount, tapped = spec["ops"][0]
        for view in t.frame["views"]:
            made = [c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len(made) == len({c["id"] for c in made}) == amount, (name, len(made))
            for card in made:
                assert card["tokenSourcePrintingKey"] == KEYS[name] and not card["printingKey"]
                assert card["ownerSeat"] == 1 and card["tapped"] == bool(tapped)
                if name == "Ral's Reinforcements":
                    assert card["name"] == "Elemental Token" and card["currentColors"] == 10
                _, power, toughness, *_ = CASES[name]["key"].split("_")
                assert (card["power"], card["toughness"]) == (int(power), int(toughness))
        if CASES[name]["key"] == "c_0_1_eldrazi_spawn_sac":
            before = t.own
            assert "牺牲" in made[0]["currentRules"] and "{C}" in made[0]["currentRules"]
            t.choose(key(made[0]))
            assert t.own["manaPool"][5] == before["manaPool"][5] + 1
            assert not any(c["id"] == made[0]["id"] for c in t.own["battlefield"])
            t.choose("undo-mana")
            assert t.own == before


def counted(t, name, kind, colors, helper, land):
    from pipeline_smoke import pay
    for i in range(len(colors)):
        turn = 1+2*i
        main(t, turn)
        t.use("hand", land)
        if i == 0 and kind in ("tapped","creatures","elves","spells_grave","deaths"):
            if kind == "elves":
                pay(t,"G")
            if kind == "spells_grave":
                pay(t,"R")
            t.use("hand",helper)
            if kind == "spells_grave":
                t.choose("player:2")
            main(t, turn)
        if i == 0 and kind in ("creatures","their_artifacts"):
            for _ in range(2 if kind == "their_artifacts" else 1):
                until(t, lambda: t.seat==2 and t.view["turn"]==2 and t.view["phase"]=="MAIN1" and not t.view["stackCount"])
                play_other(t,"Memnite")
    if kind == "deaths":
        destroy(t, helper, own_turn=True)
        until(t, lambda: not t.view["stackCount"] and t.seat == 1)
    if kind == "tapped":
        until(t,lambda:t.request["kind"]=="InputAttack")
        t.choose(f"attack:{permanent(t.own,helper)['id']}:player:2")
        t.choose("ok")
        until(t,lambda:t.view["phase"]=="MAIN2" and t.seat==1)
    if kind != "domain":
        pay(t, "WUBR" if kind=="converge" else colors)
    t.use("hand",name)
    if kind=="their_artifacts":
        t.choose("player:2")
    if kind=="hand":
        assert len(t.own["hand"]) >= 1
        return len(t.own["hand"])
    return None


def check_counted(name, spec, colors):
    kind = spec["target"][6:]
    land = ("Tundra" if name == "Ordered Migration" else "Forest") if kind == "domain" else "Mana Confluence"
    helper = {"elves":"Universal Automaton", "spells_grave":"Shock"}.get(kind,"Memnite")
    opponent = {"Swamp":30,"Murder":30} if kind=="deaths" else {"Memnite":60}
    with table({name:12,helper:4,land:44},1,life=20,opponent=opponent) as t:
        hand = counted(t, name, kind, colors, helper, land)
        _, count, tapped = spec["ops"][0]
        if hand is not None:
            count = hand
        for v in t.frame["views"]:
            item, = v["stackItems"]
            assert item["source"]["printingKey"] == KEYS[name] and item["description"] == spec["trigger"]
        until(t,lambda:not t.view["stackCount"])
        for v in t.frame["views"]:
            made = [c for c in v["players"][0]["battlefield"] if c.get("token")]
            assert len(made) == len({c["id"] for c in made}) == count, (name, len(made), count)
            assert not any(c.get("token") for c in v["players"][1]["battlefield"])
            for c in made:
                assert c["tokenSourcePrintingKey"] == KEYS[name] and not c["printingKey"]
                assert c["ownerSeat"] == 1 and c["tapped"] == bool(tapped)
                _, power, toughness, *_ = CASES[name]["key"].split("_")
                assert (c["power"], c["toughness"]) == (int(power), int(toughness))
