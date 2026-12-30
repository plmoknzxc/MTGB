"""Real SA puzzle sessions with explicit boards, phase and objective checks."""
import json
import subprocess
import tempfile
from pathlib import Path
from contextlib import contextmanager
from commander_smoke import Match, WORKER, key

MOUNTAIN="10E/376"
BOLT="2ED/162"
ISLAND="10E/368"
DRAKE="6ED/106"
PAC="10E/31"
JACE="CMM/850"
LAND="10E/364"

def card(printing,zone="battlefield",seat=1,count=1,**state):
    return dict(printing=printing,zone=zone,seat=seat,count=count,**state)

def goal(*conditions,at="state",mode="all"):
    return dict(checkAt=at,mode=mode,conditions=list(conditions))

def condition(metric,value,player="opponent",op="exactly",**kw):
    return dict(metric=metric,value=value,player=player,op=op,**kw)

@contextmanager
def puzzle(*cards,first=1,phase="MAIN1",turns=1,survive=False,objective=None,life=(20,20),bots=(),libraries=True,invalid=False):
    rows=list(cards)
    if libraries:
        rows.extend(card(ISLAND,"library",i,5) for i in (1,2))
    n=1
    for row in rows:
        if row["zone"]=="battlefield":
            row["firstId"]=n
            row.setdefault("entry",n)
            n+=row["count"]
    setup=dict(turns=turns,phase=phase,firstPlayer=first,life=life,survive=survive,rows=rows,goal=objective)
    with tempfile.TemporaryDirectory() as d:
        path=Path(d)/"start.json"
        path.write_text(json.dumps(dict(session="command",firstPlayerSeat=first,seed=11431,startingLife=20,
            formatId="none",aiSeats=bots,decks=[dict(cards=[]),dict(cards=[])],puzzle=setup)),encoding="utf-8")
        with subprocess.Popen([WORKER,path],cwd=d,text=True,encoding="utf-8",
                             stdin=subprocess.PIPE,stdout=subprocess.PIPE) as proc:
            try:
                yield json.loads(proc.stdout.readline()) if invalid else Match(proc,2)
            finally:
                if proc.poll() is None and not invalid:
                    proc.stdin.write('{"type":"shutdown","session":"command"}\n')
                    proc.stdin.flush()
                proc.wait(timeout=8)

def finish(t):
    t.advance(lambda:t.frame["type"]=="ended")
    winner=t.frame["winnerSeat"]
    assert t.frame["winnerSeats"]==[winner] and all(v["winnerSeats"]==[winner] for v in t.views)
    return winner

def opening():
    with puzzle(card(JACE,counter="LOYALTY",amount=2),card("MOM/194",counter="DEFENSE",amount=3),
                card("C19/131",counter="LORE",amount=1),card(DRAKE,seat=2,count=2),
                card(PAC,target=5),card("CMR/458",target=4),
                card(DRAKE,seat=2,damage=1,plus=1,tapped=True)) as t:
        assert t.request["kind"]=="InputPassPriority" and t.view["stackCount"]==0
        a,b=t.player(1)["battlefield"],t.player(2)["battlefield"]
        assert [(c["counters"][0]["kind"],c["counters"][0]["count"]) for c in a[:3]]==[
            ("LOYALTY",2),("DEFENSE",3),("LORE",1)]
        assert a[3]["attachedToId"]==b[1]["id"] and a[4]["attachedToId"]==b[0]["id"]
        assert b[0]["power"]==4 and b[1]["power"]==2
        assert b[2]["power"]==3 and b[2]["toughness"]==3 and b[2]["tapped"] and b[2]["damage"]==1
    with puzzle(card(PAC,enchantPlayer=2),invalid=True) as msg:
        assert msg["type"]=="invalidPuzzleAttachment" and msg["error"]=="Pacifism"
    for sim in (False,True):
        with puzzle(card("2X2/141",batch=int(sim)),card("LEG/151",seat=2,batch=int(sim))) as t:
            assert len(t.player(1)["graveyardCards"])==1
            assert len(t.player(2)["graveyardCards"])==int(sim)
            assert len(t.player(2)["battlefield"])==int(not sim)
    for order in (3,1):
        with puzzle(card("TMP/24",entry=2),card("UDS/13",entry=order,seat=2)) as t:
            assert t.player(1)["battlefield"][0]["toughness"]==(4 if order==3 else 1)
        with puzzle(card(DRAKE,entry=4),card("DDD/16",target=1,entry=2),card("2XM/52",target=1,entry=order,seat=2)) as t:
            drake=next(c for c in t.player(1)["battlefield"] if c["printingKey"]==DRAKE)
            assert drake["toughness"]==(1 if order==3 else 4)
    with puzzle(card("DDT/46"),phase="COMBAT_BEGIN") as t:
        assert t.view["phase"]=="COMBAT_BEGIN" and t.view["stackCount"]==1
        t.advance(lambda:t.request["kind"]=="InputAttack")
        assert any(c.get("token") for c in t.player(1)["battlefield"])

def goals():
    cards=[card(MOUNTAIN),card(BOLT,"hand")]
    damage=condition("damageTakenThisTurn",3)
    exact=condition("life",17)
    in_yard=condition("cardCount",1,"you",zone="graveyard",cardType="Instant",name="Lightning Bolt")
    unmet=condition("cardCount",1,"you",zone="graveyard",cardType="Sorcery")
    for objective,hp,win in [(None,20,2),(None,3,1),(goal(exact,damage,in_yard),20,1),
                   (goal(damage,unmet,mode="any"),20,1),(goal(damage,unmet),20,2),
                   (goal(exact,at="win"),20,2),(goal(damage,at="win"),3,1),
                   (goal(exact,at="win"),3,2),(goal(damage,at="survive"),3,1)]:
        with puzzle(*cards,objective=objective,life=(13,hp)) as t:
            assert t.view["turn"]==1 and t.seat==1 and t.player(1)["life"]==13
            t.play(BOLT)
            t.choose("player:2")
            assert finish(t)==win,(objective,hp,t.frame["winnerSeat"])
            assert t.view["phase"]==("CLEANUP" if hp==20 and win==2 else "MAIN1")
    for first in (1,2):
        for phase in ("MAIN1","MAIN2","END_OF_TURN","COMBAT_BEGIN"):
            with puzzle(card(MOUNTAIN),first=first,phase=phase,survive=True) as t:
                assert t.view["phase"]==phase and t.seat==first
                assert finish(t)==1 and t.view["turn"]==2 and t.view["phase"]=="UPKEEP"
    for op,value,win in [("atLeast",6,2),("atMost",5,1),("exactly",5,1)]:
        obj=goal(condition("cardCount",value,"you",op,zone="library"),at="survive")
        with puzzle(card(ISLAND),objective=obj) as t:
            assert finish(t)==win
    with puzzle(card(ISLAND),turns=2,bots=(2,)) as t:
        assert finish(t)==2 and t.view["turn"]==2

def play_and_zones():
    for sick in (True,False):
        with puzzle(card(DRAKE,sick=sick),phase="COMBAT_BEGIN") as t:
            t.advance(lambda:t.request.get("kind")=="InputAttack" or t.frame["type"]=="ended")
            if not sick:
                assert "attack-all" in t.options
                t.choose("attack-all")
                t.choose("ok")
            assert finish(t)==2 and t.player(2)["life"]==(20 if sick else 18)
    for earlier in (BOLT,DRAKE):
        # Opponent starts. An unchanged starting library draws exactly its first row next turn.
        later=DRAKE if earlier==BOLT else BOLT
        with puzzle(card(earlier,"library"),card(later,"library"),first=2,turns=2) as t:
            t.main(2,1)
            assert [c["printingKey"] for c in t.player(1)["hand"]]==[earlier]
    with puzzle(card(BOLT,"exile"),card(LAND,"graveyard"),card(ISLAND,"hand"),objective=goal(
            condition("cardCount",1,"you",zone="exile",name="Lightning Bolt"),
            condition("cardCount",1,"you",zone="graveyard",cardType="Land"),
            condition("cardCount",1,"you",zone="hand",name="Island"))) as t:
        assert finish(t)==1 and t.view["turn"]==1
    with puzzle(card(MOUNTAIN,"hand"),card(BOLT,"hand"),life=(16,3),bots=(2,)) as t:
        t.play(MOUNTAIN)
        t.main(1,1)
        t.play(BOLT)
        t.choose("player:2")
        assert finish(t)==1 and t.player(2)["life"]==0

if __name__=="__main__":
    opening()
    goals()
    play_and_zones()
    print("PASS puzzle setup, counter projection, attachments, layers, simultaneous worlds, deadlines, objectives, combat and AI")
