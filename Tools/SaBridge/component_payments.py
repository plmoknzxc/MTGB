"""Supplemental live wire tests for choosing between similar additional-cost objects."""
from single166_checks import LAND, advance, held, play, seen, table, target
from component_lab import EITHER
from scenarios171 import COMPONENT_CASES
from pipeline_smoke import pay


def exercise(name, plan, select_artifact=False):
    payment=plan["payment"]
    discard=payment.startswith("Discard")
    creature="Phyrexian Walker"
    artifact="Bone Saw"
    mana=plan["cost"].split()
    colors=[c for c in mana if not c.isdigit()]+["G"]*sum(int(c) for c in mana if c.isdigit())
    with table({name:12,creature:10,artifact:10,LAND:28},1,life=150) as t:
        def ready():
            return t.request["kind"]=="InputPassPriority" and not t.view["stackCount"]

        for turn in range(1,50,2):
            advance(t,name,lambda:ready() and t.seat==1 and t.view["turn"]==turn and t.view["phase"]=="MAIN1")
            field=t.own["battlefield"]
            if held(t,1,LAND) and len(field)<len(colors):
                play(t,1,LAND)
            if len(t.own["battlefield"])>=len(colors) and all(held(t,1,v) for v in (name,creature,artifact,LAND)):
                break
        else:
            raise AssertionError((name,"missing fixture"))
        if not discard:
            for item in (creature,artifact):
                play(t,1,item)
                advance(t,name,ready)
        pay(t,colors)
        spell=target(held(t,1,name))
        old=t.own
        play(t,1,name)
        assert t.request["kind"]=="InputSelectCardsFromList"
        allowed={k for k in t.options if k.startswith("card:")}
        if discard:
            candidates=[c for c in old["hand"] if target(c)!=spell and
                        (payment!="Discard<1/Land>" or c["name"]==LAND)]
        else:
            candidates=[c for c in old["battlefield"] if c["name"]==creature or
                        (payment==EITHER and c["name"]==artifact)]
        assert allowed==set(map(target,candidates)), (name,allowed,candidates)
        # Choose a specific instance, even when another copy shares its name.
        wanted=LAND if payment=="Discard<1/Land>" else artifact if discard or select_artifact else creature
        chosen=next(target(c) for c in reversed(candidates) if c["name"]==wanted)
        t.choose(spell,reject=True)
        t.choose(chosen)
        assert "ok" in t.options
        t.choose(chosen)
        assert "ok" not in t.options
        t.choose(chosen)
        t.choose("ok")
        seen(t,name,"spell")
        zone="hand" if discard else "battlefield"
        assert {target(c) for c in t.own[zone]}=={target(c) for c in old[zone]}-{chosen,spell}
        assert t.own["graveyard"].count(wanted)==old["graveyard"].count(wanted)+1
        advance(t,name,ready)
        assert name in t.own["graveyard"]
        print(name,payment,wanted,"OK",flush=True)


if __name__=="__main__":
    for name,(_,_,entry) in COMPONENT_CASES.items():
        plan=entry["plan"]
        if plan.get("payment") in ("Discard<1/Card>","Discard<1/Land>","Sac<1/Creature>",EITHER):
            exercise(name,plan)
            if plan["payment"]==EITHER:
                exercise(name,plan,True)
