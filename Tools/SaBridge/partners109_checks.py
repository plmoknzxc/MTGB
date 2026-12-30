"""Registered companion vs. ordinary sideboard and both legal partner targets."""
from land_smoke import table
from equipment_smoke import key
from static_smoke import main, permanent

def check(name,spec,colors):
    if spec["target"]=="Companion":
        for registered in [False,True]:
            with table({"Forest":60},1,reserve={name:1},companion=name if registered else None) as t:
                assert len(t.own["commandCards"])==int(registered)
                assert len(t.own["sideboardCards"])==int(not registered)
                if not registered:
                    continue
                card=t.own["commandCards"][0]
                assert card["name"]==name
                assert t.frame["views"][1]["players"][0]["commandCards"][0]["name"]==name
                for turn in (1,3,5):
                    main(t,turn)
                    assert key(card) not in t.options
                    t.use("hand","Forest")
                t.choose(key(card))
                assert not t.view["stackCount"] and not t.own["commandCards"]
                assert any(c["name"]==name for c in t.own["hand"])
                for turn in (7,9):
                    main(t,turn)
                    t.use("hand","Forest")
                t.use("hand",name)
                main(t,11)
                t.use("battlefield",name)
                assert t.own["manaPool"]==[1,1,1,1,1,0]
                t.choose("undo-mana")
                assert not permanent(t.own,name)["tapped"]
        return
    for seat in [1,2]:
        with table({name:12,"Forest":48},1) as t:
            for turn in (1,3,5,7):
                main(t,turn)
                t.use("hand","Forest")
            t.use("hand",name)
            t.forward(lambda:t.request["kind"]=="InputSelectTargets")
            assert "搭档" in t.request["message"]
            t.choose(f"player:{seat}")
            main(t,9)
            c=permanent(t.own,name)
            t.forward(lambda:t.request["kind"]=="InputAttack")
            t.choose(f"attack:{c['id']}:player:2")
            t.choose("ok")
            t.forward(lambda:t.opp["life"]==18)
            assert not permanent(t.own,name)["tapped"]
