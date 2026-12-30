"""Counter the discard trigger, alternate spell or graveyard ability in a live duel."""
import json
import os
from pathlib import Path
from land_smoke import table, KEYS
from static_smoke import main
from evasion_smoke import play_other
from batch76_smoke import fuel_symbols
from auto_family import APPROVED


def counter(name,spec,spell):
    answer="Counterspell" if spell else "Stifle"
    madness=spec["lifecycle"]=="Madness"
    with table({name:12,"Merfolk Looter":12,"Mana Confluence":36},1,life=40,
               opponent={"Island":30,answer:30}) as t:
        for i in range(max(3,len(fuel_symbols(spec["cost"])))):
            turn=1+2*i
            if i in (1,2):
                t.forward(lambda:t.seat==2 and t.view["turn"]==turn-1 and t.view["phase"]=="MAIN1")
                play_other(t,"Island")
            main(t,turn)
            t.use("hand","Mana Confluence")
            if turn==3:
                t.use("hand","Merfolk Looter")
        t.use("battlefield","Merfolk Looter")
        t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList")
        t.use("hand",name)
        t.choose("ok")
        if not madness:
            t.use("graveyardCards",name)
        elif spell:
            t.forward(lambda:t.request["kind"]=="InputConfirm")
            t.choose("yes")
        item,=t.view["stackItems"]
        assert item["kind"]==("spell" if spell else "trigger" if madness else "ability")
        assert item["source"]["printingKey"]==KEYS[name]
        t.forward(lambda:t.seat==2)
        play_other(t,answer)
        t.choose("stack:"+str(item["id"]))
        assert t.view["stackCount"]==2
        main(t,turn)
        for view in t.frame["views"]:
            side,opp=view["players"]
            assert answer in opp["graveyard"]
            assert not any(c["name"]==name for c in side["battlefield"])
            assert [c["printingKey"] for c in side["exileCards"]]==([] if spell else [KEYS[name]])
            assert [c["printingKey"] for c in side["graveyardCards"]]==([KEYS[name]] if spell else [])


def bot_madness(name,spec):
    land=dict(B="Swamp",G="Forest",R="Mountain")[spec["cost"][-1]]
    with table({"Mind Rot":20,"Swamp":40},1,life=100,ai=True,opponent={name:35,land:25}) as t:
        for turn in (1,3,5):
            main(t,turn)
            t.use("hand","Swamp")
        main(t,7)
        t.use("hand","Mind Rot")
        t.choose("player:2")
        t.forward(lambda:t.view["stackCount"]==2)
        assert all(x["description"]==spec["trigger"] for x in t.view["stackItems"])
        assert len(t.opp["exileCards"])==2
        t.forward(lambda:t.view["stackItems"][0]["kind"]=="spell")
        assert t.view["stackItems"][0]["castFrom"]=="Exile"
        main(t,7)
        expected=2 if spec["cost"]=="B" else 1
        assert not t.opp["exileCards"] and t.opp["graveyard"].count(name)==2-expected
        assert sum(c["name"]==name for c in t.opp["battlefield"])==expected

def bot_copy(name,spec):
    from pipeline_smoke import pay
    land=dict(G="Forest",U="Island",W="Plains")[spec["cost"][-1]]
    with table({"Glimpse the Unthinkable":20,"Mana Confluence":40},1,life=100,ai=True,
               opponent={name:12,land:48}) as t:
        t.use("hand","Mana Confluence")
        main(t,3)
        t.use("hand","Mana Confluence")
        pay(t,"UB")
        t.use("hand","Glimpse the Unthinkable")
        t.choose("player:2")
        main(t,3)
        assert name in t.opp["graveyard"]
        for _ in range(6):
            t.forward(lambda: any(c.get("token") for c in t.opp["battlefield"]) or
                      t.view["turn"]>=18 or "confirm-cards" in t.options)
            if "confirm-cards" not in t.options:
                break
            t.choose("confirm-cards")
        token,=[c for c in t.opp["battlefield"] if c.get("token")]
        assert token["tokenSourcePrintingKey"]==KEYS[name] and token["ownerSeat"]==2
        assert name in [c["name"] for c in t.opp["exileCards"]]


if __name__=="__main__":
    specs=json.loads(Path(os.environ.get("MTGB_SA_TRIAL",APPROVED)).read_bytes())["checks"]
    count=bots=0
    for name,spec in specs.items():
        if spec.get("lifecycle") not in {"Embalm","Eternalize","Madness"}:
            continue
        counter(name,spec,False)
        count+=1
        if spec["lifecycle"]=="Madness":
            counter(name,spec,True)
            count+=1
            bot_madness(name,spec)
        else:
            bot_copy(name,spec)
        bots+=1
    assert count>=22 and bots>=16
    print("PASS",count,"response scenarios and",bots,"bot scenarios")
