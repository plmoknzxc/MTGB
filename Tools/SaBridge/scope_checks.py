"""Cast each continuous source, then inspect both sides of the same public state."""
from land_smoke import table
from static_smoke import main, permanent


def check(name, spec, colors):
    from pipeline_smoke import pay
    if name in {"Frenzy Sliver","Virulent Sliver","First Sliver's Chosen","Syphon Sliver","Bonescythe Sliver","Hunter Sliver"}:
        check_attack(name, colors)
        if name == "Hunter Sliver":
            check_attack(name, colors, False)
    if spec["effect"] in {"Ward1", "WardLife"}:
        for accept in (False, True):
            check_ward(name, accept)
    land = "Wastes" if "C" in colors else "Mana Confluence"
    with table({name:12, "Ornithopter":4, land:44}, 1, life=40) as t:
        for i in range(len(colors)):
            turn = 2*i+1
            main(t, turn)
            t.use("hand", land)
        t.use("hand", "Ornithopter")
        main(t, turn)
        if land != "Wastes":
            pay(t, colors)
        t.use("hand", name)
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["kind"] == "spell" and item["source"]["name"] == name
            assert "FLYING" in permanent(view["players"][0],"Ornithopter")["keywords"]
        main(t, turn)
        for view in t.frame["views"]:
            owner = view["players"][0]
            source = permanent(owner, name)
            host = permanent(owner, "Ornithopter")
            assert source["creature"] == spec["creature"]
            if spec["scope"] == "self":
                power, tough = map(int,spec["lines"][2][3:].split("/"))
                selector = spec["selector"]
                hand = len(t.own["hand"])
                x = {"Artifact":1, "Untapped":1, "Always":1, "Empty":1,
                     "TappedLands":1, "Wastes":len(colors), "Hand":hand,
                     "Hand7":int(hand >= 7), "Hand1":int(hand <= 1), "Hand0":int(hand == 0)}.get(selector,0)
                dp, dt = spec["change"]
                assert (source["power"],source["toughness"]) == (power+x*dp,tough+x*dt), name
                assert (host["power"],host["toughness"]) == (0,2)
                continue
            hit = spec["scope"] != "enemy" and spec["selector"] in {
                "Machine","Artifact","Artifact,Enchantment","Historic","Flying","Creature","Untapped","AirIsland"}
            dp,dt = spec["change"] if hit else (0,0)
            effect = spec["effect"] if hit else "-"
            if effect == "Humility":
                assert (host["power"],host["toughness"]) == (1,1)
                assert not host["currentRules"] and host["originalRules"].startswith("Flying")
            else:
                assert (host["power"],host["toughness"]) == (dp,2+dt)
            assert ("FLYING" in host["keywords"]) == (effect not in {"Ground","Humility"})
            if effect == "Black":
                assert host["currentColors"] == 4 and host["hasColorBaseline"]
            expected = {"Haste":"HASTE","Reach":"REACH","Shroud":"SHROUD","Hexproof":"HEXPROOF",
                        "ProtB":"PROTECTION","ProtR":"PROTECTION","Forestwalk":"LANDWALK",
                        "Myriad":"MYRIAD"}.get(effect)
            if expected:
                assert expected in host["keywords"], (name,host["keywords"])


def check_attack(name, colors, accept=True):
    from pipeline_smoke import pay
    from equipment_smoke import key
    with table({name:16, "Mana Confluence":44}, 1, life=40, opponent={"Memnite":60}) as t:
        for i in range(len(colors)):
            turn = 1+2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
        pay(t, colors)
        t.use("hand", name)
        main(t, turn)
        provoke = name == "Hunter Sliver"
        if provoke:
            t.forward(lambda: t.view["turn"] == turn+1 and t.seat == 2 and t.view["phase"] == "MAIN1")
            for _ in range(2):
                t.choose(key(t.frame["views"][1]["players"][1]["hand"][0]))
                t.forward(lambda: t.seat == 2 and not t.view["stackCount"])
        main(t, turn+2)
        attacker = permanent(t.own, name)["id"]
        t.forward(lambda: t.request["kind"] == "InputAttack" and t.seat == 1)
        t.choose(f"attack:{attacker}:player:2")
        t.choose("ok")
        if provoke:
            assert t.request["kind"] == "InputSelectTargets" and "挑衅" in t.request["message"]
            target, other = [c["id"] for c in t.opp["battlefield"]]
            t.choose(f"card:{target}")
            assert "挑衅" in t.view["stackItems"][0]["description"]
            t.forward(lambda: "yes" in t.options)
            assert "重置目标生物" in t.request["message"]
            t.choose("yes" if accept else "no")
            t.forward(lambda: t.request["kind"] == "InputBlock")
            if accept:
                assert "ok" not in t.options
                t.choose(f"block:{other}:{attacker}")
                assert "ok" not in t.options
                t.choose("ok", reject=True)
                t.choose(f"block-remove:{other}")
                t.choose(f"block:{target}:{attacker}")
            assert "ok" in t.options
            t.choose("ok")
        t.forward(lambda: t.view["phase"] == "MAIN2")
        damage = {"Hunter Sliver":0 if accept else 1, "Frenzy Sliver":2, "Virulent Sliver":1,
                  "First Sliver's Chosen":4, "Bonescythe Sliver":4, "Syphon Sliver":2}[name]
        assert t.opp["life"] == 40-damage
        if name == "Virulent Sliver":
            assert [(v["kind"], v["count"]) for v in t.opp["counters"]] == [("POISON",1)]
        if name == "Syphon Sliver":
            assert t.own["life"] == 40-len(colors)+2


def check_ward(name, pay_cost):
    from equipment_smoke import key
    life = name == "Hag of Mage's Doom"
    land = "Swamp" if life else "Plains"
    deck = {name:12,land:48} if life else {name:12,"Eager Cadet":4,land:44}
    other = {"Unsummon":24, "Island":36}
    with table(deck,1,life=40,opponent=other) as t:
        def opponent_main(turn):
            t.forward(lambda: t.view["turn"] == turn and t.view["phase"] == "MAIN1"
                      and t.seat == 2 and not t.view["stackCount"])

        def play(card):
            hand = t.frame["views"][1]["players"][1]["hand"]
            t.choose(key(next(c for c in hand if c["name"] == card)))

        for turn in (1,3,5):
            main(t,turn)
            t.use("hand",land)
            if not life and turn == 1:
                t.use("hand","Eager Cadet")
            if turn == 5:
                break
            opponent_main(turn+1)
            play("Island")
        t.use("hand",name)
        main(t,5)
        opponent_main(6)
        victim = name if life else "Eager Cadet"
        target = permanent(t.own,victim)
        assert "WARD" in target["keywords"]
        play("Unsummon")
        if t.request["kind"] == "InputSelectTargets":
            t.choose(key(target))
        assert any("守护" in item["description"] for item in t.view["stackItems"])
        t.forward(lambda:"yes" in t.options)
        assert t.seat == 2 and ("2点生命" if life else "{1}") in t.request["message"]
        t.choose("yes" if pay_cost else "no")
        opponent_main(6)
        assert (target["id"] in [c["id"] for c in t.own["battlefield"]]) != pay_cost
        assert t.opp["life"] == 40-(2 if life and pay_cost else 0)
        assert sum(c["tapped"] for c in t.opp["battlefield"]) == 1+int(pay_cost and not life)
