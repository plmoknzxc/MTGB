"""Hand, hidden information, delayed casting and alternate costs from both seats."""
from equipment_smoke import key
from land_smoke import table, KEYS
from static_smoke import main,permanent

LAND="Mana Confluence"
ALLY="Universal Automaton"

def mana(cost):
    return ''.join("G"*int(s) if s.isdigit() else s[0] for s in cost.split())

def timed(name,spec,colors):
    from pipeline_smoke import pay
    suspend=spec['target']=="Suspend"
    for accept in ([False,True] if suspend else [True]):
        with table({name:12,LAND:48},1,life=60) as t:
            spend=mana(spec["cost"]) if suspend else colors
            if name=="Pentad Prism":spend="RG"
            turn=1
            for i in range(len(spend)):
                turn=2*i+1
                main(t,turn)
                t.use("hand",LAND)
            pay(t,spend)
            t.use("hand",name)
            if suspend:
                t.choose(next(k for k,v in t.options.items() if "延缓" in v))
                count=spec["ops"][0][1]
                assert t.own['exileCards'][0]['counters'][0]['count']==count
                t.forward(lambda:t.request['kind']=='InputConfirm')
                turn+=2*count
                assert t.view['turn']==turn
                t.choose('yes' if accept else 'no')
                main(t,turn)
                if not accept:
                    assert t.own['exileCards'][0]['printingKey']==KEYS[name]
                    continue
            else:
                if name=="Zagoth Crystal":t.choose("choice:0")
                main(t,turn)
            origin=permanent(t.own,name)
            assert origin['printingKey']==KEYS[name]
            before=t.own
            t.choose(key(origin))
            opts={k:v for k,v in t.options.items() if k!='cancel'}
            assert len(opts)=={"Zagoth Crystal":3,"Workhorse":1,"Sol Talisman":1}.get(name,5)
            t.choose(next(iter(opts)))
            assert sum(t.own["manaPool"])=={"Sol Talisman":2,"Lotus Bloom":3}.get(name,1)
            t.choose("undo-mana")
            assert t.own==before

def ward(name):
  for accept in (False,True):
    with table({name:12,"Forest":48},1,opponent={"Mountain":36,"Shock":24}) as t:
        for turn in range(1,6,2):
            main(t,turn)
            t.use('hand','Forest')
            if turn==5:
                t.use('hand',name)
                t.choose(next(k for k,v in t.options.items() if "面朝下" in v))
                main(t,turn)
            def oppmain():
                t.forward(lambda:t.view["turn"]==turn+1 and t.seat==2 and t.view["phase"]=="MAIN1" and not t.view['stackCount'])
            oppmain()
            def play(n):
                t.choose(key(next(c for c in t.frame["views"][1]["players"][1]["hand"] if c["name"]==n)))
            play("Mountain")
            oppmain()
        hidden=permanent(t.own,"面朝下的生物")
        play("Shock")
        t.choose(key(hidden))
        assert t.frame["views"][1]["stackItems"][0]["description"]=="守护 {2}"
        assert name not in str(t.frame["views"][1]) and KEYS[name] not in str(t.frame["views"][1])
        t.forward(lambda:"yes" in t.options)
        assert '守护' in t.request['message'] and t.seat==2
        t.choose("yes" if accept else "no")
        oppmain()
        assert any(c['name']==name for c in t.own['graveyardCards']) == accept

def check(name,spec,colors):
    from pipeline_smoke import pay
    if spec['ops'][0][0]=="Disguise":ward(name)
    target=spec["target"]
    cost=spec["cost"]
    helper=ALLY if cost.startswith(('Return','Discard')) else "Memnite" if target=='Surge' else "Shock" if target=='Spectacle' or "Disguise" in spec["ops"][0] else None
    deck={name:12,helper:19,LAND:29} if helper else {name:12,LAND:48}
    with table(deck,1,life=70) as t:
        def lands(n,turn=1):
            main(t,turn)
            while sum(c['name']==LAND for c in t.own['battlefield'])<n:
                t.use('hand',LAND)
                if sum(c['name']==LAND for c in t.own['battlefield'])<n:
                    turn+=2
                    main(t,turn)
            return turn
        if target=='Morph':
            turn=lands(3)
            if cost.startswith("Return"):
                for i in range(2):
                    pay(t,"G")
                    t.use("hand",helper)
                    main(t,turn)
                turn+=2
                main(t,turn)
            pay(t,"GGG")
            t.use("hand",name)
            t.choose(next(k for k,v in t.options.items() if "面朝下" in v))
            for v in t.frame['views']:
                card=v['stackItems'][0]['source']
                assert not card["printingKey"] and card["faceDown"]
            main(t,turn)
            private=permanent(t.own,"面朝下的生物")
            assert private["knownFacePrintingKey"]==KEYS[name]
            other=permanent(t.frame['views'][1]['players'][0],"面朝下的生物")
            assert "knownFacePrintingKey" not in other and not other["printingKey"]
            if '<' not in cost:
                turn=lands(len(mana(cost)),turn+2)
                pay(t,mana(cost))
            life=t.own['life']
            t.choose(key(private))
            if cost.startswith(("Return","Discard")):
                assert t.request["kind"]=="InputSelectCardsFromList"
                choices=[o for o in t.request['options'] if o['id'].startswith('card:')]
                assert len(choices)>=2
                t.choose(choices[-1]['id'])
                t.choose('ok')
            if "PayLife" in cost:assert t.own['life']==life-5
            for v in t.frame['views']:
                new=permanent(v['players'][0],name)
                assert new["id"]==private["id"] and new["printingKey"]==KEYS[name]
            return
        first="GG" if target=="Foretell" else mana(cost)
        turn=lands(len(first)+int(target=="Spectacle"))
        if target in ("Surge","Spectacle"):
            if target=="Surge":
                t.use('hand',helper)
            else:
                pay(t,"R")
                t.use('hand',helper)
                t.choose("player:2")
            main(t,turn)
        pay(t,first)
        assert t.use('hand',name)["printingKey"]==KEYS[name]
        text={'Warp':'跃迁','Surge':'潮涌','Spectacle':'揭幕','Foretell':'预示','Plot':'预谋'}[target]
        t.choose(next(k for k,v in t.options.items() if v.startswith(text)))
        main(t,turn)
        if target in ("Surge","Spectacle"):
            permanent(t.own,name)
            return
        if target=='Warp':
            permanent(t.own,name)
            t.forward(lambda:bool(t.own["exileCards"]))
        ex,=t.own['exileCards']
        assert key(ex) not in t.options
        if target=="Foretell":
            assert ex['knownFacePrintingKey']==KEYS[name]
            other,=t.frame['views'][1]['players'][0]['exileCards']
            assert not other["printingKey"] and name not in str(other) and 'knownFaceName' not in other
        else:assert ex['printingKey']==KEYS[name]
        later=mana(cost) if target=="Foretell" else colors if target=="Warp" else ""
        turn=lands(max(len(later),5 if name=="Dust Animus" else 0),turn+2)
        pay(t,later)
        t.choose(key(ex))
        main(t,turn)
        assert not t.own['exileCards']
        assert permanent(t.own,name)["printingKey"]==KEYS[name]
