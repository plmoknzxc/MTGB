"""Expedition command decisions on the same protocol used by the Unity host."""
from expedition_traits_smoke import setup, deploy, PLAINS, key, RING

MEMNITE="DCI/61"

def carried(t,printing):
    return key(next(c for c in t.player(1)["commandCards"] if c.get("printingKey")==printing))

def enter():
    for effect,tapped,words in [
        ("wound_right_leg",True,set()),
        ("aether_zhalfirin_ward",False,{"HEXPROOF","INDESTRUCTIBLE"})
    ]:
        with setup(effect,carry=[RING]) as t:
            t.main(1,1)
            t.play(PLAINS)
            t.main(1,1)
            t.choose(carried(t,RING))
            t.main(1,1)
            item=next(c for c in t.player(1)["battlefield"] if c["printingKey"]==RING)
            assert item["tapped"]==tapped and set(item["keywords"])==words
    with setup("wound_right_leg","chest_relic_of_vigor") as t:
        assert not deploy(t,1)["tapped"]
    for n in ["chest_relic_of_agility","chest_relic_of_arts"]:
        with setup(n,carry=[RING]) as t:
            t.main(1,1)
            t.choose(carried(t,RING))
            t.main(1,1)
            assert [c["printingKey"] for c in t.player(1)["battlefield"]]==[RING]

def scry():
    for n,seat,kind in [("chest_idol_of_broodhearts",1,"Surveil"),
                        ("chest_idol_of_many_eyes",1,"Scry"),("wrathful_foresight",2,"Scry")]:
        with setup(n) as t:
            t.advance(lambda:t.request["kind"]==kind)
            assert t.seat==seat
            t.choose(next(k for k in t.options if k.startswith("scry-bottom:")))
            assert len(t.player(seat)["graveyardCards"])==int(kind=="Surveil")

def attacking():
    for name,seat,damage,hand in [
            ("npc_tyvar_flame",1,4,7),("chest_sigil_of_jeskai",1,2,8),
            ("cursed_berserker",2,4,8),("wrathful_aggression",2,2,9)]:
        with setup(name) as t:
            deploy(t,seat)
            t.advance(lambda:t.request["kind"]=="InputAttack" and t.seat==seat)
            before=t.player(3-seat)["life"]
            t.choose("attack-all")
            t.choose("ok")
            t.advance(lambda:t.view["phase"]=="MAIN2")
            assert before-t.player(3-seat)["life"]==damage, name
            assert t.player(seat)["handCount"]==hand,(name,t.player(seat)["handCount"])

def second_spell():
    with setup("wound_arm",carry=[MEMNITE]) as t:
        deploy(t,1)
        assert t.player(1)["life"]==17
        t.choose(carried(t,MEMNITE))
        t.main(1,1)
        assert t.player(1)["life"]==14

def draw():
    with setup("chest_charm_of_high_score") as t:
        deploy(t,1)
        t.main(2,2)
        assert t.player(1)["handCount"]==7
    with setup("npc_henzie_so_moderate",carry=[MEMNITE]) as t:
        deploy(t,1)
        assert t.player(1)["handCount"]==7 and carried(t,MEMNITE) not in t.options

def optional():
    for accept in (True,False):
        for name in ("chest_idol_of_darkness","chest_idol_of_dread"):
            with setup(name) as t:
                t.advance(lambda:t.request["kind"]=="InputConfirm")
                t.choose("yes" if accept else "no")
                t.main(1,1)
                p=t.player(1)
                assert p["life"]==17-int(accept and name.endswith("dread"))
                assert p["handCount"]==7+int(accept and name.endswith("darkness"))
                assert sum(c["power"] for c in p["battlefield"])==int(accept and name.endswith("dread"))
        for n in ("chest_charm_of_ascendancy","chest_charm_of_the_traveler"):
            with setup(n) as t:
                dog=deploy(t,1)
                t.advance(lambda:t.request["kind"]=="InputSelectTargets")
                assert t.request["sourceCard"]["currentType"] and t.request["sourceCard"]["zone"]=="Command"
                t.choose(key(dog) if accept else "ok")
                t.main(2,2)
                after=next(c for c in t.player(1)["battlefield"] if c.get("commander"))
                assert after["power"]==2+int(accept and n.endswith("ascendancy"))
                assert (after["id"]!=dog["id"])==(accept and n.endswith("traveler"))
    with setup("chest_charm_of_ascendancy",carry=[MEMNITE]) as t:
        deploy(t,1)
        t.choose(carried(t,MEMNITE))
        t.advance(lambda:t.request["kind"]=="InputSelectCardsFromList")
        assert t.request["maxCount"]==2
        for c in t.player(1)["battlefield"]:
            if c["creature"]: t.choose(key(c))
        t.choose("ok")
        t.main(2,2)
        assert sorted(c["power"] for c in t.player(1)["battlefield"] if c["creature"])==[2,3]

def choices():
    for mode,lost,hand,power in [("choice:0",1,7,[0]),("choice:1",2,8,[]),("choice:2",3,7,[3]),("skip",0,7,[])]:
        with setup("npc_henzie_connections") as t:
            t.advance(lambda:t.request["kind"]=="dialog")
            t.choose(mode)
            t.main(1,1)
            p=t.player(1)
            assert p["life"]==17-lost and p["handCount"]==hand
            assert [c["power"] for c in p["battlefield"]]==power
    for index in range(5):
        for name in ["chest_relic_of_monuments","chest_relic_of_prisms"]:
            with setup(name,carry=["A25/36"]) as t:
                t.advance(lambda:t.request["kind"]=="dialog")
                t.choose(f"choice:{index}")
                t.main(1,1)
                t.play(PLAINS)
                t.main(1,1)
                if name.endswith("monuments"):
                    assert (carried(t,"A25/36") in t.options)==(index==0)
                else:
                    t.choose(key(t.player(1)["commanders"][0]))
                    t.main(1,1)
                    assert t.player(1)["life"]==17+int(index==0)

def land_offer():
    with setup("chest_omen_of_burgeoning") as t:
        t.main(2,2)
        t.play(PLAINS)
        t.advance(lambda:t.request["kind"]=="InputConfirm")
        t.choose("yes")
        t.advance(lambda:t.request["kind"]=="InputSelectCardsFromList")
        assert all(o["card"]["zone"]=="Hand" for o in t.request["options"] if o["id"].startswith("card:"))
        t.choose(key(t.player(1)["hand"][0]))
        if t.request["kind"]=="InputSelectCardsFromList":t.choose("ok")
        t.main(2,2)
        assert t.player(1)["handCount"]==6 and len(t.player(1)["battlefield"])==1

if __name__=="__main__":
    for check in (enter,scry,attacking,second_spell,draw,optional,choices,land_offer):
        check()
        print("PASS expedition",check.__name__)
