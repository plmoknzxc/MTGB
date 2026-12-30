"""Check the third M12 pair via the same two-seat requests used by Unity."""
from equipment_smoke import key
from evasion_smoke import play_other, second
from land_smoke import KEYS, table
from limited_window_checks import resolve
from second_pair_checks import attack
from static_smoke import main, permanent


def stack_spell(name, colors, copy):
    from pipeline_smoke import pay
    for spell in (["Shock", "Opt"] if copy else ["Shock"]):
        with table({name:12, spell:4, "Mana Confluence":44}, 1, life=60) as t:
            for turn in (1, 3, 5):
                main(t, turn)
                t.use("hand", "Mana Confluence")
            pay(t, colors + ["R" if spell == "Shock" else "U"])
            t.use("hand", spell)
            if spell == "Shock":
                t.choose("player:1")
            t.use("hand", name)
            target, = [k for k in t.options if k.startswith("stack:")]
            t.choose(target)
            assert t.view["stackCount"] == 2
            resolve(t)
            if spell == "Shock":
                assert "保留原目标" in t.request["message"]
                assert set(t.options) == {"player:1", "player:2"}
                t.choose("player:2")
            assert t.view["stackCount"] == 1 + int(copy)
            assert all(item["source"]["printingKey"] == KEYS[spell] for item in t.view["stackItems"])
            if spell == "Shock":
                resolve(t)
                assert t.opp["life"] == 58 and t.own["life"] == 57
                if copy:
                    resolve(t)
                    assert t.own["life"] == 55

    # Multiple targets are kept in order. A second click on the same
    # object must never submit an illegal duplicate to the rules engine.
    with table({name:12, "Frost Breath":4, "Mana Confluence":44}, 1, life=60,
               opponent={"Memnite":60}) as t:
        t.use("hand","Mana Confluence")
        second(t)
        for _ in range(3):
            play_other(t,"Memnite")
            resolve(t)
        for turn in (3,5,7,9):
            main(t,turn)
            t.use("hand","Mana Confluence")
        pay(t, ["U","G","G"] + colors)
        t.use("hand","Frost Breath")
        a,b,c = [key(x) for x in t.opp["battlefield"]]
        t.choose(a)
        t.choose(b)
        t.choose("ok")
        t.use("hand",name)
        t.choose(next(o for o in t.options if o.startswith("stack:")))
        resolve(t)
        assert "第 1 个目标" in t.request["message"]
        t.choose(c)
        assert "第 2 个目标" in t.request["message"]
        t.choose(c,reject=True)
        t.choose(b)
        resolve(t)
        assert [card["tapped"] for card in t.opp["battlefield"]] == [False,True,True]
        if copy:
            resolve(t)
            assert all(card["tapped"] for card in t.opp["battlefield"])


def check(name, spec, colors):
    from pipeline_smoke import pay
    case = spec["target"]
    if case in ("Retarget", "CopySpell"):
        return stack_spell(name, colors, case == "CopySpell")
    if case == "Islands5":
        for count in (4, 5):
            with table({name:12, "Island":count*8, "Forest":48-count*8}, 1) as t:
                for i in range(6):
                    main(t, 1+2*i)
                    t.use("hand", "Island" if i<count else "Forest")
                t.use("hand", name)
                resolve(t)
                main(t, 13)
                t.forward(lambda: t.request["kind"]=="InputAttack" or t.view["phase"]=="MAIN2")
                assert (t.request["kind"]=="InputAttack") == (count==5)
                if count==5:
                    attack(t, permanent(t.own, name))
        return
    with table({name:12, "Memnite":4, "Mana Confluence":44}, 1, life=60,
               opponent={"Fugitive Wizard":20, "Island":40}) as t:
        t.use("hand", "Memnite")
        resolve(t)
        helper = permanent(t.own, "Memnite")
        t.use("hand", "Mana Confluence")
        second(t)
        play_other(t, "Island")
        play_other(t, "Fugitive Wizard")
        resolve(t)
        other = permanent(t.opp, "Fugitive Wizard")
        for i in range(1, len(colors)):
            main(t, 2*i+1)
            t.use("hand", "Mana Confluence")
        main(t, max(3, 2*len(colors)-1))
        pay(t, colors)
        t.use("hand", name)
        if case in ("ColorBurn", "TapRuin", "CombatDraw"):
            if case=="TapRuin":
                assert key(permanent(t.opp,"Island")) in t.options
            else:
                t.choose(key(other if case=="CombatDraw" else helper), reject=True)
            t.choose(key(helper if case=="CombatDraw" else other))
        assert t.view["stackItems"][0]["source"]["printingKey"] == KEYS[name]
        resolve(t)
        if case=="DiscardZombie":
            before=t.own["hand"]
            t.use("battlefield", name)
            assert "弃两张牌" in t.request["message"]
            t.choose(key(before[0]))
            assert "ok" not in t.options
            t.choose("cancel")
            assert t.own["hand"] == before
            t.use("battlefield", name)
            for c in before[-2:]:
                t.choose(key(c))
            t.choose("ok")
            assert [key(c) for c in t.own["hand"]] == [key(c) for c in before[:-2]]
            resolve(t)
            token = permanent(t.own, "Zombie Token")
            assert (token["power"],token["toughness"],token["currentColors"]) == (2,2,4)
        elif case=="AttackXR":
            main(t, 13)
            attack(t, permanent(t.own,name))
            t.choose("player:2")
            resolve(t)
            assert "支付" in t.request["message"]
            t.choose("yes")
            assert "另需支付" in t.request["message"]
            assert set(t.options)=={f"choice:{i}" for i in range(6)}
            t.choose("choice:6", reject=True)
            t.choose("choice:3")
            assert t.opp["life"]==57
            assert sum(c["tapped"] for c in t.own["battlefield"] if c["name"]=="Mana Confluence")==4
        elif case=="LureAttack":
            main(t, 5)
            t.forward(lambda:t.seat==1 and t.view["turn"]==6)
            t.use("battlefield", name)
            t.choose(key(helper), reject=True)
            t.choose(key(other))
            resolve(t)
            t.forward(lambda:t.request["kind"]=="InputAttack")
            assert "ok" not in t.options
            t.choose(f"attack:{other['id']}:player:1")
            t.choose("ok")
        elif case=="Pox":
            for seat, prompt in [(1,"弃掉"),(2,"弃掉"),(1,"牺牲")]:
                assert t.seat==seat and prompt in t.request["message"]
                t.choose(next(iter(t.options)))
                t.choose("ok")
            assert (t.own["life"],t.opp["life"])==(57,59)
            assert len(t.own["battlefield"])==1 and not t.opp["battlefield"]
            assert [len(p["graveyardCards"]) for p in [t.own,t.opp]]==[4,3]
        elif case=="CombatDraw":
            before=t.own["handCount"]
            attack(t, helper)
            t.forward(lambda:t.view["stackCount"] or t.view["phase"]=="MAIN2")
            assert "战斗伤害" in t.view["stackItems"][0]["description"]
            resolve(t)
            assert t.own["handCount"]==before+1 and t.opp["life"]==59
        elif case=="TapRuin":
            t.forward(lambda:t.seat==2 and t.request["kind"]=="InputAttack")
            t.choose(f"attack:{other['id']}:player:1")
            t.choose("ok")
            assert "横置" in t.view["stackItems"][0]["description"]
            resolve(t)
            assert t.opp["graveyardCards"][-1]["name"]==other["name"]
            assert t.own["graveyardCards"][-1]["name"]==name
        else:
            assert case=="ColorBurn"
            assert t.opp["graveyardCards"][-1]["name"]==other["name"]
