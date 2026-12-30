"""Exercise the keyword choices using player-visible IDs in a real two-seat worker."""
from land_smoke import table, KEYS
from equipment_smoke import key
from static_smoke import main, permanent

LAND="Mana Confluence"
ALLY="Universal Automaton"

def check(name,spec,colors):
    from pipeline_smoke import pay
    target=spec['target']
    amplify=any(k.startswith("Amplify:") for k in spec['keys'])
    helper=amplify or target in ('Enlist','Champion','Amplify','Cascade')
    qty=19 if amplify else 14 if helper else 0
    with table({name:12,**({ALLY:qty} if qty else {}),LAND:48-qty},1,life=70,
               opponent={'Memnite':60} if target=='Provoke' else None) as t:
        turn=1
        t.use('hand',LAND)
        if target in ('Enlist','Champion'):
            pay(t,'G')
            t.use('hand',ALLY)
            main(t,turn)
        for i in range(1,len(colors)):
            if target=='Provoke' and i==1:
                t.forward(lambda:t.seat==2 and t.view['turn']==2 and t.view["phase"]=="MAIN1")
                for enemy in t.frame['views'][1]['players'][1]['hand'][:2]:
                    t.choose(key(enemy))
                    t.forward(lambda:t.seat==2 and not t.view["stackCount"])
            turn+=2
            main(t,turn)
            t.use('hand',LAND)
        pay(t,colors)
        card=t.use('hand',name)
        assert card["printingKey"]==KEYS[name]
        if target=='Cascade':
            count=spec['keys'].count("Cascade")
            while t.request['kind'] not in ('InputPassPriority','InputConfirm'):
                t.choose(next(iter(t.options)))
            for i in range(count):
                t.forward(lambda:t.request['kind']=='InputConfirm')
                assert '倾曳' in t.request['message'] and 'yes' in t.options
                t.choose('yes' if not i else 'no')
            main(t,turn)
            permanent(t.own,ALLY)
        if target=='Champion':
            t.forward(lambda:'yes' in t.options)
            t.choose('yes')
            assert t.request.get('selectionPurpose')!='librarySearch'
            t.choose(key(permanent(t.own,ALLY)))
            t.choose('ok')
            main(t,turn)
            assert all(c['name']!=ALLY for c in t.own['battlefield'])
        if amplify:
            t.forward(lambda:t.request['kind']=='InputSelectCardsFromList')
            cards=[c for c in t.own['hand'] if c['name']==ALLY][:2]
            assert len(cards)==2
            for c in cards:t.choose(key(c))
            t.choose('ok')
            assert t.request['kind']=='RevealCards' and t.seat==2
            assert {x['id'] for x in t.request['previewCards']}=={x['id'] for x in cards}
            t.choose('confirm-cards')
        main(t,turn)
        c=permanent(t.own,name)
        if target=="Provoke" and amplify:assert c["counters"][0]["count"]==4
        if target not in ('Enlist','Provoke','Double team'):return
        if target=='Provoke' and turn==1:
            t.forward(lambda:t.seat==2 and t.view['turn']==2 and t.view["phase"]=="MAIN1")
            for enemy in t.frame['views'][1]['players'][1]['hand'][:2]:
                t.choose(key(enemy))
                t.forward(lambda:t.seat==2 and not t.view["stackCount"])
        main(t,turn+2)
        t.forward(lambda:t.request['kind']=='InputAttack' and t.seat==1)
        t.choose('attack:'+str(c['id'])+':player:2')
        t.choose('ok')
        if target=='Provoke':
            assert t.request['kind']=='InputSelectTargets'
            t.choose(next(k for k in t.options if k.startswith("card:")))
            t.forward(lambda:'yes' in t.options)
            t.choose("yes")
        if target=='Enlist':
            assert "征召" in t.request["message"]
            before=int(permanent(t.own,name)["power"])
            ally=permanent(t.own,ALLY)
            t.choose(key(ally))
            t.choose('ok')
            assert permanent(t.own,ALLY)['tapped']
            assert t.view['stackCount']==1 and int(permanent(t.own,name)["power"])==before
            t.forward(lambda:t.seat==2)
            assert t.view["stackCount"]==1
            t.forward(lambda:not t.view["stackCount"])
            assert int(permanent(t.own,name)["power"])==before+int(ally["power"])
        if target=='Double team':
            before=sum(x['name']==name for x in t.own['hand'])
            t.forward(lambda:not t.view['stackCount'])
            copies=[x for x in t.own['hand'] if x['name']==name]
            assert len(copies)==before+1 and all(x['printingKey']==KEYS[name] for x in copies)
