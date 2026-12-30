"""Exercise partial attack and block declarations without committing invalid teams."""
from land_smoke import KEYS,table
from static_smoke import main, permanent
from evasion_smoke import play_other


def check_grave(name, spec, colors):
    from pipeline_smoke import pay
    if "Cycling:2" in spec["keys"]:
        with table({name:12,"Mana Confluence":48}, 1, life=40) as t:
            for turn in (1,3):
                main(t,turn)
                t.use("hand","Mana Confluence")
            pay(t,"GG")
            before=t.own["libraryCount"]
            t.use("hand",name)
            t.choose("choice:0")
            item,=t.view["stackItems"]
            assert item["source"]["zone"]=="Hand" and item["description"]=="抓一张牌。"
            main(t,3)
            assert t.own["libraryCount"]==before-1
            main(t,5)
            pay(t,colors)
            t.use("graveyardCards",name)
            assert t.view["stackItems"][0]["description"]==spec["trigger"]
            main(t,5)
            assert not permanent(t.own,name)["summoningSick"]
    counters = spec["graveAbility"].startswith("Scavenge:")
    with table({name:12, "Memnite":12, "Mana Confluence":36}, 1, life=40, opponent={"Ornithopter":60}) as t:
        main(t, 1)
        t.forward(lambda: t.seat==1 and t.request["kind"]=="InputSelectCardsFromList")
        t.use("hand", name)
        main(t, 5)
        src = next(c for c in t.own["graveyardCards"] if c["name"] == name)
        key = "card:"+str(src["id"])
        if counters or colors:
            t.choose(key, reject=True)
        t.use("hand","Memnite")
        turn = 5
        for i in range(len(colors)):
            turn = 5+2*i
            main(t, turn)
            t.use("hand","Mana Confluence")
        main(t, turn)
        pay(t,colors)
        t.choose(key)
        if counters:
            assert t.request["kind"]=="InputSelectTargets"
            assert t.request["sourceCard"]["zone"]=="Graveyard" and t.request["abilityText"]==spec["trigger"]
            t.choose(key,reject=True)
            t.choose("cancel")
            t.choose(key)
            t.use("battlefield","Memnite")
        item, = t.view["stackItems"]
        assert item["kind"]=="ability" and item["description"]==spec["trigger"]
        assert item["source"]["zone"]=="Graveyard" and item["source"]["printingKey"]==KEYS[name]
        assert bool(t.own["exileCards"])==counters
        main(t, turn)
        if counters:
            ally = permanent(t.own,"Memnite")
            power = int(spec["lines"][2][3:].split("/")[0])
            assert ally["power"]==ally["toughness"]==1+power
        else:
            assert not permanent(t.own,name)["summoningSick"]
            t.forward(lambda:t.view["stackCount"])
            assert t.view["phase"]=="END_OF_TURN" and t.view["stackItems"][0]["description"]=="破坟：放逐此生物。"
            t.forward(lambda:not t.view["stackCount"])
        assert all(view["players"][0]["exileCards"][0]["printingKey"]==KEYS[name] for view in t.frame["views"])


def check_combat_trigger(name, spec, colors):
    from pipeline_smoke import pay
    kind, _, value = spec["combatTrigger"].partition(":")
    afflict = kind == "Afflict"
    prowess = "Prowess" in spec["keys"]
    ally = kind in ("Battle cry", "Training", "Melee")
    cards = {name: 12, "Mana Confluence": 48}
    if ally or prowess:
        cards = {name: 12, "Watchwolf" if ally else "Black Lotus": 12, "Mana Confluence": 36}
    with table(cards, 1, life=40, opponent={"Ornithopter":60}) as t:
        turn = 1
        for i in range(len(colors)):
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if i == 0 and afflict:
                for _ in range(2):
                    t.forward(lambda: t.seat == 2 and t.view["turn"] == 2
                              and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
                    play_other(t, "Ornithopter")
            turn += 2
        main(t, turn)
        pay(t,colors)
        t.use("hand",name)
        main(t,turn)
        c = permanent(t.own,name)
        power, toughness = map(int,spec["lines"][2][3:].split("/"))
        assert c["printingKey"] == KEYS[name] and (c["power"], c["toughness"]) == (power,toughness)
        assert set(c["keywords"]) == {k.split(":")[0].upper().replace(" ","_") for k in spec["keys"]}
        if afflict:
            assert "AFFLICT:"+value in c["currentKeywordDetails"] == c["originalKeywordDetails"]
        if ally:
            turn += 2
            main(t,turn)
            pay(t,"GW")
            t.use("hand","Watchwolf")
        turn += 2
        main(t,turn)
        def trigger(text):
            for view in t.frame["views"]:
                item = view["stackItems"][0]
                assert item["kind"] == "trigger" and item["source"]["id"] == c["id"]
                assert item["description"] == text, (name,item["description"],text)
        if prowess:
            t.use("hand","Black Lotus")
            trigger(spec["triggerTexts"]["PROWESS"])
            main(t,turn)
            assert permanent(t.own,name)["power"] == power + 1
        t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
        t.choose("attack-all")
        t.choose("ok")
        if afflict:
            t.forward(lambda:t.request["kind"]=="InputBlock")
            for blocker in t.opp["battlefield"]:
                t.choose(f"block:{blocker['id']}:{c['id']}")
            t.choose("ok")
        t.forward(lambda:t.view["stackCount"]>0)
        assert t.view["stackCount"] == 1 and t.opp["life"] == 40
        trigger(spec.get("triggerTexts",{}).get("AFFLICT",spec["trigger"]))
        t.forward(lambda:not t.view["stackCount"])
        counter = int(kind in ("Training","Dethrone"))
        bonus = counter + int(kind=="Melee") + int(prowess)
        for view in t.frame["views"]:
            host = permanent(view["players"][0],name)
            assert (host["power"],host["toughness"]) == (power+bonus,toughness+bonus)
            if ally:
                assert permanent(view["players"][0],"Watchwolf")["power"] == 3 + (kind=="Battle cry")
            assert view["players"][1]["life"] == 40 - (int(value) if afflict else 0)
        t.forward(lambda:t.view["phase"]=="MAIN2" or "confirm-amount" in t.options)
        if "confirm-amount" in t.options:
            t.choose("confirm-amount")
        t.forward(lambda:t.view["phase"]=="MAIN2")
        loss = int(value) if afflict else (power+bonus)*(1+("Double Strike" in spec["keys"])) + 3*ally + (kind=="Battle cry")
        assert t.opp["life"] == 40-loss
        t.forward(lambda:t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
        assert permanent(t.own,name)["power"] == power + counter
        if ally:
            assert permanent(t.own,"Watchwolf")["power"] == 3


def check_competing_blocks():
    # Two creatures that cannot block alone can still block together.
    for split in (False, True):
        with table({"Prized Unicorn": 22, "Forest": 38}, 1,
                   opponent={"Jackal Familiar": 24, "Mountain": 36}) as t:
            for turn in (1, 3, 5, 7, 9):
                main(t, turn)
                if turn <= 7:
                    t.use("hand", "Forest")
                if turn >= 7:
                    t.use("hand", "Prized Unicorn")
                if turn in (1, 3):
                    t.forward(lambda: t.seat == 2 and t.view["turn"] == turn + 1
                              and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
                    if turn == 1:
                        play_other(t, "Mountain")
                    play_other(t, "Jackal Familiar")
            main(t, 11)
            t.forward(lambda: t.request["kind"] == "InputAttack" and t.seat == 1)
            t.choose("attack-all")
            t.choose("ok")
            t.forward(lambda: t.request["kind"] == "InputBlock")
            a, b = [c["id"] for c in t.own["battlefield"] if c["attacking"]]
            x, y = [c["id"] for c in t.opp["battlefield"] if c["name"] == "Jackal Familiar"]
            assert t.seat == 2 and "ok" not in t.options
            t.choose("ok", reject=True)
            t.choose(f"block:{x}:{a}")
            assert "ok" not in t.options
            t.choose(f"block:{y}:{b if split else a}")
            assert "ok" in t.options
            t.choose(f"block-remove:{x}")
            t.choose("ok", reject=True)
            t.choose(f"block:{x}:{a}")
            assert not any(c["blocking"] for c in t.opp["battlefield"])
            t.choose("ok")
            for view in t.frame["views"]:
                defenders = view["players"][1]["battlefield"]
                targets = {c["id"]: c["blockedAttackerIds"] for c in defenders if c["blocking"]}
                assert targets == {x: [a], y: [b if split else a]}
            t.forward(lambda: t.view["phase"] == "MAIN2" or "confirm-amount" in t.options)
            if not split:
                t.choose("confirm-amount")
            t.forward(lambda: t.view["phase"] == "MAIN2")
            assert t.opp["life"] == (20 if split else 18)
            assert sum(c["name"] == "Prized Unicorn" for c in t.own["battlefield"]) == (0 if split else 1)
    print("PASS competing lures with two restricted blockers")


def check_forced_blocks(name,spec,colors):
    from pipeline_smoke import pay
    kind=spec["blockRequirement"]
    # Two zero-power flyers allow both assignments to be inspected before damage.
    with table({name:12,"Mana Confluence":48},1,life=40,opponent={"Ornithopter":60}) as t:
        for i in range(len(colors)):
            turn=1+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        pay(t,colors)
        t.use("hand",name)
        for view in t.frame["views"]:
            assert view["stackItems"][0]["source"]["printingKey"]==KEYS[name]
        main(t,turn)
        card=permanent(t.own,name)
        assert card["printingKey"]==KEYS[name]
        assert [card["power"],card["toughness"]]==list(map(int,spec["lines"][2][3:].split("/")))
        assert set(card["keywords"])=={k.split(":")[0].upper() for k in spec["keys"] if k.split(":")[0] in {"Haste","Wither","Deathtouch","Scavenge"}}
        for _ in range(2):
            t.forward(lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1" and not t.view["stackCount"])
            play_other(t,"Ornithopter")
        main(t,turn+2)
        t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
        t.choose("attack-all")
        t.choose("ok")
        t.forward(lambda:t.request["kind"]=="InputBlock")
        assert t.seat==2 and "ok" not in t.options
        t.choose("ok",reject=True)
        x,y=[c["id"] for c in t.opp["battlefield"]]
        def block(b):
            t.choose(f"block:{b}:"+str(card["id"]))
        block(x)
        assert not any(c["blocking"] for c in t.opp["battlefield"])
        assert [c["id"] for c in t.frame["views"][1]["players"][1]["battlefield"] if c["blocking"]]==[x]
        assert ("ok" in t.options)==(kind=="one")
        if kind!="one":
            t.choose("ok",reject=True)
        block(y)
        assert "ok" in t.options
        t.choose(f"block-remove:{x}")
        assert ("ok" in t.options)==(kind=="one")
        if kind!="one":
            block(x)
        t.choose("ok")
        for view in t.frame["views"]:
            defenders=view["players"][1]["battlefield"]
            assert sum(c["blocking"] for c in defenders)==(1 if kind=="one" else 2)
        t.forward(lambda:t.view["phase"]=="MAIN2" or "confirm-amount" in t.options)
        if "confirm-amount" in t.options:
            assert t.seat==1 and kind!="one"
            t.choose("confirm-amount")
            t.forward(lambda:t.view["phase"]=="MAIN2")
        assert t.opp["life"]==40
        assert 2-len(t.opp["battlefield"])==min(1 if kind=="one" else 2,
            card["power"] if "Deathtouch" in spec["keys"] else card["power"]//2),name


def check_formation(name,spec,colors):
    from pipeline_smoke import pay
    tag=spec["ops"][0][0]
    with table({name:10,"Gigantosaurus":18,"Mana Confluence":32},1,
               life=50,opponent={"Memnite":60}) as t:
        for turn in range(1,14,2):
            main(t,turn)
            t.use("hand","Mana Confluence")
            if turn in (9,11):
                pay(t,"GGGGG")
                t.use("hand","Gigantosaurus")
        pay(t,colors)
        t.use("hand",name)
        main(t,13)
        card=permanent(t.own,name)
        mates=[c["id"] for c in t.own["battlefield"] if c["name"]=="Gigantosaurus"]
        assert len(mates)==2
        t.forward(lambda:t.seat==2 and t.view["turn"]==14 and t.view["phase"]=="MAIN1")
        # Free attacker needs a full turn under the opponent's control.
        play_other(t,"Memnite")
        main(t,15)
        t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
        t.choose("attack:"+str(card["id"])+":player:2")
        assert ("ok" in t.options)==(tag=="Block")
        if tag!="Block":
            t.choose("ok",reject=True)
        t.choose("attack:"+str(mates[0])+":player:2")
        assert ("ok" in t.options)==(tag!="Triple")
        t.choose("attack-all")
        assert "ok" in t.options
        t.choose("reset-attacks")
        t.choose("ok")
        t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==2)
        t.choose("attack-all")
        t.choose("ok")
        t.forward(lambda:t.request["kind"]=="InputBlock")
        suffix=":"+str(permanent(t.opp,"Memnite")["id"])
        t.choose("block:"+str(card["id"])+suffix)
        assert ("ok" in t.options)==(tag in ("Attack","Color"))
        if "ok" not in t.options:
            t.choose("ok",reject=True)
        for i,other in enumerate(mates):
            t.choose("block:"+str(other)+suffix)
            assert ("ok" in t.options)==(i==1 or tag!="Triple")
        t.choose("block-remove:"+str(card["id"]))
        t.choose("block-remove:"+str(mates[1]))
        t.choose("ok")
        main(t,17)
        assert "Memnite" in t.opp["graveyard"]
        t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
        t.choose("attack-all")
        before=t.opp["life"]
        t.choose("ok")
        t.forward(lambda:t.view["phase"]=="MAIN2")
        assert before-t.opp["life"]==20+card["power"]
