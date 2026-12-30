"""Death is a zone transition. Keep target choices and source identity distinct."""
from land_smoke import table, KEYS
from static_smoke import main, permanent
from equipment_smoke import key
from evasion_smoke import play_other


def check(name,spec,colors):
    from pipeline_smoke import pay, check_result, check_extended
    group=spec["target"]=="Group:Creature"
    player=spec["target"] in ("Player","Opponent","Any")
    helper="Universal Automaton" if spec["target"]=="Wall" or spec.get("tribe") else "Memnite"
    opponent="Island" if spec["target"]=="Land" else "Memnite"
    with table({name:12,"Murder":4,helper:16,"Mana Confluence":28},1,
               life=40,opponent={opponent:60}) as t:
        t.use("hand","Mana Confluence")
        if helper!="Memnite":
            pay(t,"G")
        t.use("hand",helper)
        t.forward(lambda:t.seat==2 and t.view["turn"]==2 and t.view["phase"]=="MAIN1")
        play_other(t,opponent)
        for i in range(1,max(3,len(colors))):
            turn=1+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        pay(t,colors)
        t.use("hand",name)
        main(t,turn+2)
        src=permanent(t.own,name)
        mine,theirs=permanent(t.own,helper),permanent(t.opp,opponent)
        pay(t,"GBB")
        t.use("hand","Murder")
        t.choose(key(src))
        t.forward(lambda:t.request["kind"]=="InputSelectTargets" or
                  t.view["stackCount"] and t.view["stackItems"][0]["kind"]=="trigger")
        dead=next(c for c in t.own["graveyardCards"] if c["printingKey"]==KEYS[name])
        assert dead["id"]!=src["id"] and src not in t.own["battlefield"]
        index=int("YouCtrl" not in spec["target"] and spec["target"]!="Wall")
        dest=theirs if index else mine
        if t.request["kind"]=="InputSelectTargets":
            r=t.request
            assert r["abilityKind"]=="trigger" and r["abilityText"]==spec["trigger"]
            assert r["sourceCardId"]==dead["id"] and r["sourceCard"]["id"]==dead["id"]
            t.choose("cancel",reject=True)
            t.choose(key(src),reject=True)
            t.choose("player:2" if player else key(dest))
        for view in t.frame["views"]:
            item,=view["stackItems"]
            assert item["source"]["id"]==dead["id"] and item["description"]==spec["trigger"]
        if player:
            return check_extended(t,name,spec,True)
        if group:
            t.forward(lambda:not t.view["stackCount"])
            for view in t.frame["views"]:
                for side,c in enumerate((mine,theirs)):
                    state=view["players"][side]
                    assert not any(k["id"]==c["id"] for k in state["battlefield"])
                    assert c["name"] in state["graveyard"]
            return
        check_result(t,name,spec,index,dest,None)
