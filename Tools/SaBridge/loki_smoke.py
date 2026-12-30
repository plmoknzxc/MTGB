"""God of Mischief. Four real decision seats plus an AI-led control."""
from collections import Counter
from commander_smoke import game, registered, DOG, PLAINS, key

LOKI="god-of-mischief"
FREE="10E/336"
PACT="FUT/103"
ARMY="SOM/174"
ALARM="CMR/41"
DOG_DECK=registered({PLAINS:99},DOG)
TRICKS=['时间戏法','壮丽幻象','无序之主','择乱而行','秘法欺瞒','祸乱降临','混乱使者','幻境揭幕','谋士洞见','随兴织法']


def order(*cards):
    cards=list(cards)+[PLAINS]*(99-len(cards))
    return dict(registered(Counter(cards),DOG),mainOrder=cards)


def board(t, used):
    leader=t.view['lokiSeat']
    for v in t.views:
        assert v["commanderEvent"]==LOKI and v["lokiSeat"]==leader
        assert not v.get("twoHeadedGiant")
        for player in v["players"]:
            if player["seat"]!=leader:
                assert not player["effectMarkers"]
                continue
            g=player["effectMarkers"][0]
            assert g["name"]=="洛基的诡计"
            assert [c["name"] for c in g["lokiTricks"]]==TRICKS
            assert all(c["rules"] for c in g["lokiTricks"])
            assert {i for i,c in enumerate(g["lokiTricks"]) if c["marked"]}==set(used)


def pick(t,trick,used=()):
    t.advance(lambda: t.request["kind"]=="ChooseOptions")
    board(t, used)
    assert t.seat==t.view['lokiSeat']
    assert t.request["sourceCard"]["name"]=="洛基的诡计"
    assert t.request["modal"] and t.request["minCount"]==t.request["maxCount"]==1
    assert len(t.options)==10-len(used)
    k=next(k for k,v in t.options.items() if v.startswith(TRICKS[trick]))
    context=t.request["contextId"]
    t.choose(k)
    assert t.request["contextId"]==context and t.request["selectedCount"]==1
    assert sum(1 for o in t.request["options"] if o.get("selected"))==1
    t.choose("reset-cards")
    assert "confirm-cards" not in t.options
    t.choose(k)
    t.choose("confirm-cards")
    board(t, [*used,trick])


def opener(leader=1):
    with game([DOG_DECK]*4,first=leader,event=LOKI) as t:
        t.advance(lambda:t.request["kind"]=="ChooseOptions")
        assert t.view["lokiSeat"]==leader
        for p in t.view["players"]:
            assert p["life"]==60 and p["handCount"]==7+int(p["seat"]==leader)
        pick(t,1)
        assert t.view["stackCount"]==1
        t.main(1,leader)
        illusions=t.player(leader)["battlefield"]
        assert len(illusions)==3 and all(c["name"].startswith("Illusion") and int(c["power"])==int(c["toughness"])==3 for c in illusions)
        t.main(2,leader%4+1)
        assert all(p["handCount"]==7+int(p["seat"]!=leader) for p in t.view["players"])
        pick(t,0,[1])
        t.main(3,leader)
        board(t,[])
        t.send(dict(type="concede",seat=leader))
        assert set(t.frame["winnerSeats"])=={1,2,3,4}-{leader}


def hero_priority(leader=1):
    hero=[(leader+i-1)%4+1 for i in (1,2,3)]
    a,b,c=hero
    deck=order(PLAINS,FREE,PACT,ARMY,FREE,PACT)
    with game([deck]*4,first=leader,event=LOKI,saved=True) as t:
        pick(t,1)
        t.main(2,a)

        def expect(who,n,resume=0):
            assert t.request["kind"]=="InputPassPriority",t.request["kind"]
            assert t.seat==who, (t.seat,who,n,t.view["phase"])
            assert t.view["turn"]==2 and t.view["phase"]=="MAIN1"
            assert all((v["prioritySeat"],v["stackCount"],v["heroAfterStackSeat"])==(who,n,resume) for v in t.views)

        for who in hero:
            expect(who,0)
            t.send(dict(type="respond",seat=who,requestId=t.request["requestId"],option="ok",heroHandoff=True))
        expect(a,0)
        t.choose("ok")
        expect(b,0)
        t.play(PLAINS)
        for who in (b,c):
            expect(who,0)
            t.choose("ok")
        expect(a,0)
        t.play(FREE)
        expect(leader,1,b)
        base=t.view["stackItems"][0]["id"]
        t.choose("ok")
        expect(b,1,b)
        t.play(PACT)
        for who in (leader,c,a,b):
            expect(who,2,b)
            t.choose("ok")
        expect(leader,1,b)
        assert t.view["stackItems"][0]["id"]==base
        t.play(PACT)
        for who in (*hero,leader):
            expect(who,2,b)
            t.choose("ok")
        for who in (leader,b,c,a):
            expect(who,1,b)
            t.choose("ok")
        expect(b,0)
        t.play(FREE)
        expect(leader,1,c)
        t.choose("ok")
        expect(c,1,c)
        t.play(PACT)
        expect(leader,2,c)
        t.choose("ok")
        expect(a,2,c)
        t.play(PACT)
        for n,order_ in [(3,(leader,b,c,a)),(2,(leader,a,b,c)),(1,(leader,c,a,b))]:
            for who in order_:
                expect(who,n,c)
                t.choose("ok")
        expect(c,0)


def field(t,seat):
    return [c for c in t.player(seat)["battlefield"] if c["creature"]]


def creatures(t):
    t.main(1,1)
    t.play(PLAINS)
    t.main(1,1)
    t.choose(key(t.player(1)["commanders"][0]))
    t.main(1,1)
    t.play(ARMY)
    for card in (ARMY,FREE):
        for seat in (2,3,4):
            t.main(2,seat)
            t.play(card)
    t.advance(lambda:t.request["kind"]=="ChooseOptions")
    assert all(len(field(t,q))==2 for q in range(1,5))


def targeted(i):
    with game([order(PLAINS,ARMY,FREE)]*4,event=LOKI,saved=True) as t:
        pick(t,4)
        creatures(t)
        pick(t,i,[4])
        if i==2:
            c=next(c for c in field(t,1) if c.get("commander"))
            t.choose(key(c))
        if i==5:
            t.choose("player:2")
        if i in (3,6):
            for q in (2,3,4):
                c,other=field(t,q)
                assert key(c) in t.options and key(other) in t.options
                t.choose(key(c))
                assert key(other) not in t.options
            t.choose("ok")
        assert t.view["stackCount"]==1
        t.main(3,1)
        counts=[len(field(t,q)) for q in range(1,5)]
        if i==2:
            assert all(int(c["power"])==2 for c in field(t,1))
        if i==3: assert counts==[2,1,1,1],counts
        if i==5: assert counts==[2,0,2,2],counts
        if i==6:
            assert counts==[5,1,1,1],counts
            assert all(not c["tapped"] for c in field(t,1))
        if i==9:
            assert all(c["tapped"] for q in (2,3,4) for c in field(t,q))
        t.main(4,2)
        if i in (2,6): assert all(len(field(t,q))==2 for q in range(1,5))
        if i==2: assert sorted(int(c["power"]) for c in field(t,1))==[1,2]
        if i==9: assert all(c["tapped"] for q in (2,3,4) for c in field(t,q))


def discount():
    with game([order(PLAINS,ALARM)]+[DOG_DECK]*3,event=LOKI,saved=True) as t:
        pick(t,4)
        t.main(1,1)
        t.play(PLAINS)
        t.main(1,1)
        t.play(ALARM)
        t.main(1,1)
        assert len(field(t,1))==2


def reveal():
    deck=order(*([PLAINS]*8+[PLAINS,ARMY,PLAINS]))
    with game([deck]+[DOG_DECK]*3,event=LOKI,saved=True) as t:
        pick(t,7)
        t.advance(lambda:"confirm-cards" in t.options)
        for q in (2,3,4):
            assert q==t.seat
            t.choose("confirm-cards")
        t.main(1,1)
        assert t.player(1)["handCount"]==9 and len(t.player(1)["battlefield"])==2


def insight(one):
    with game([order(ALARM)]+[DOG_DECK]*3,event=LOKI,saved=True) as t:
        pick(t,8)
        t.advance(lambda:"yes" in t.options)
        t.choose("yes" if one else "no")
        t.main(1,1)
        assert t.player(1)["handCount"]==11+int(one)
        if one: assert t.player(1)["graveyardCards"][0]["printingKey"]==ALARM


def heroes_attack():
    with game([order(PLAINS,ARMY,FREE)]*4,event=LOKI,saved=True) as t:
        pick(t,4)
        creatures(t)
        pick(t,0,[4])
        t.main(4,2)
        for seat in (2,3,4):
            t.advance(lambda:t.request["kind"]=="InputAttack")
            assert t.seat==seat and t.view["turn"]==4,(t.seat,t.view["turn"])
            assert {o["defenderId"] for o in t.request["options"] if o["id"].startswith("attack:")}=={1}
            t.choose("attack-all")
            t.choose("ok")
        t.advance(lambda:t.view["phase"]=="MAIN2")
        assert [t.player(s)["life"] for s in range(1,5)]==[57,60,60,60]


def ai_rounds():
    with game([DOG_DECK]*4,first=3,ai=[1,2,4],event=LOKI) as t:
        pick(t,4)
        pick(t,1,[4])
        t.main(3,3)
        assert len(field(t,3))==3
        t.send(dict(type="concede",seat=3))
        assert set(t.frame["winnerSeats"])=={1,2,4}
    with game([DOG_DECK]*4,first=3,ai=[3],event=LOKI) as t:
        t.main(2,4)
        assert t.view["lokiSeat"]==3
        assert sum(c["marked"] for c in t.player(3)["effectMarkers"][0]["lokiTricks"])==1
        t.send(dict(type="concede",seat=1))
        assert t.player(1)["eliminated"]
        assert not t.player(2)["eliminated"]
        t.main(2,2)
        t.send(dict(type="concede",seat=4))
        t.send(dict(type="concede",seat=2))
        assert t.frame["winnerSeats"]==[3]


def no_targets():
    for i in (2,3,6):
        with game([DOG_DECK]*4,event=LOKI) as t:
            pick(t,i)
            assert t.view["stackCount"]==int(i!=2)
            t.main(1,1)
            board(t,[i])


if __name__=="__main__":
    opener(2)
    hero_priority(1)
    hero_priority(3)
    discount()
    reveal()
    insight(True)
    insight(False)
    for trick in (2,3,5,6,9):
        targeted(trick)
    no_targets()
    heroes_attack()
    ai_rounds()
    print("God of Mischief: 10 tricks, team visibility, nested responses, shared combat, AI and elimination passed")
