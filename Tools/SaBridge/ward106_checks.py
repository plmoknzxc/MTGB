"""Pay and decline ward from the other seat. Do not expose its hand to seat one."""
from land_smoke import table
from equipment_smoke import key
from static_smoke import main, permanent
from evasion_smoke import play_other
from lifecycle_checks import landcycle

def check(name,spec,colors):
    from pipeline_smoke import pay
    evidence=spec["target"]=="Evidence"
    if not evidence:
        landcycle(name,[("Swamp","2")])
    for accept in [True,False]:
        opponent={"Island":17,"Unsummon":17,"Marauding Brinefang":26} if evidence else {"Island":30,"Unsummon":30}
        with table({name:12,"Mana Confluence":48},1,life=50,opponent=opponent) as t:
            for turn in range(1,len(colors)*2,2):
                main(t,turn)
                t.use("hand","Mana Confluence")
                if turn==1 or (turn==3 and evidence):
                    t.forward(lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
                    play_other(t,"Island")
                    if turn==3 and evidence:
                        play_other(t,"Marauding Brinefang")
                        t.choose(next(k for k,v in t.options.items() if "海岛循环" in v))
                        t.forward(lambda:t.request.get("selectionPurpose")=="librarySearch")
                        t.choose("ok")
            main(t,turn)
            pay(t,colors)
            t.use("hand",name)
            if not evidence:t.choose("choice:0")
            main(t,turn)
            c=permanent(t.own,name)
            def oppmain():
                t.forward(lambda:t.seat==2 and t.view["phase"]=="MAIN1" and not t.view["stackCount"])
            oppmain()
            play_other(t,"Unsummon")
            t.choose(key(c))
            assert t.view["stackCount"]==2
            assert "守护" in t.view["stackItems"][0]["description"]
            t.forward(lambda:"yes" in t.options)
            assert t.seat==2 and ("搜证" if evidence else "弃") in t.request["message"]
            t.choose("yes" if accept else "no")
            if accept and t.request["kind"]=="InputSelectCardsFromList":
                assert t.seat==2
                cards=[o["card"] for o in t.request["options"] if "card" in o]
                assert cards and not t.frame["views"][0]["players"][1].get("hand")
                chosen=next(c for c in cards if c['name']=='Marauding Brinefang') if evidence else cards[-1]
                t.choose(key(chosen))
                t.choose("ok")
            oppmain()
            assert any(x["name"]==name for x in t.own["battlefield"])!=accept
            if accept and evidence:
                assert any(c["name"]=="Marauding Brinefang" for c in t.opp["exileCards"])
            elif accept:
                assert chosen["name"] in t.opp["graveyard"]
