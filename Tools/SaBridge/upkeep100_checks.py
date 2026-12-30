"""Maintenance decisions must be offered only to the paying seat."""
from land_smoke import table, KEYS
from static_smoke import main, permanent
from cycling_smoke import menu
from equipment_smoke import key

LAND="Mana Confluence"

def additional(name,spec,colors):
    from pipeline_smoke import pay
    target=spec['target']
    ally={'Sacrifice':'Memnite','Reveal':'Universal Automaton','Exile':'Street Wraith'}[target]
    for cash in [False,True]:
        mana=colors.copy()
        if cash:
            for part in spec['cost'].split():
                mana.extend('G'*int(part) if part.isdigit() else part)
        with table({name:12,ally:19,LAND:29},1,life=70) as t:
            for i in range(len(mana)):
                turn=i*2+1
                main(t,turn)
                t.use("hand",LAND)
                if i==0 and target!="Reveal":
                    for _ in range(3):
                        if target=="Sacrifice":t.use("hand",ally)
                        else:t.choose(menu(t,ally,False))
                        main(t,turn)
            pay(t,mana)
            before=t.own
            t.use("hand",name)
            k="choice:"+str(int(cash!=(target=="Exile")))
            assert k in t.options,(name,k,t.options)
            t.choose(k)
            if not cash:
                assert spec['trigger'] in t.request['message']
                t.choose("cancel")
                assert t.own==before
                t.use("hand",name)
                t.choose(k)
                options=[o for o in t.request['options'] if o['id'].startswith('card:')]
                assert all(o['card']['name']==ally or target=='Reveal' and o['card']['name']==name for o in options)
                for o in options[-(2 if target=='Exile' else 1):]:t.choose(o['id'])
                t.choose("ok")
                if target=="Reveal":
                    assert t.request["kind"]=="RevealCards" and t.seat==2
                    shown,=t.request['previewCards']
                    assert shown['id']==options[-1]['card']['id']
                    t.choose("confirm-cards")
            main(t,turn)
            assert permanent(t.own,name)["printingKey"]==KEYS[name]

def check(name,spec,colors):
    from pipeline_smoke import pay
    helper={'Phyrexian Soulgorger':'Memnite','Jötun Grunt':'Street Wraith'}.get(name)
    deck={name:12,helper:19,LAND:29} if helper else {name:12,LAND:48}
    rival={'Memnite':60} if name=="Sheltering Ancient" else None
    target=spec['target']
    for accept in ([None] if target=="Quality" else [True,False]):
        with table(deck,1,life=70,opponent=rival) as t:
            for i in range(len(colors)):
                turn=1+2*i
                main(t,turn)
                t.use('hand',LAND)
                if not i and helper:
                    for _ in range(3):
                        if helper=="Memnite": t.use("hand",helper)
                        else:t.choose(menu(t,helper,False))
                        main(t,turn)
                if not i and rival:
                    t.forward(lambda:t.view["turn"]==2 and t.seat==2 and t.view['phase']=='MAIN1')
                    for enemy in t.frame['views'][1]['players'][1]['hand'][:2]:
                        t.choose(key(enemy))
                        t.forward(lambda:t.seat==2 and not t.view['stackCount'])
            pay(t,colors)
            assert t.use("hand",name)["printingKey"]==KEYS[name]
            main(t,turn)
            source=permanent(t.own,name)
            if target=="Quality":return
            rounds=2 if target=="Cumulative" and name!="Jötun Grunt" else 1
            for i in range(1,rounds+1):
                t.forward(lambda:t.request["kind"]=="InputConfirm")
                assert t.seat==1 and t.view["turn"]==turn+2*i and t.view['phase']=='UPKEEP'
                assert spec['cost'] in t.request["message"]
                if target=='Cumulative':assert f"共 {i} 次" in t.request["message"]
                t.choose("yes" if accept else "no")
                if not accept:
                    assert any(c["name"]==name for c in t.own["graveyardCards"])
                    break
                while t.request['kind']=='InputSelectCardsFromList':
                    assert t.seat==1
                    if 'ok' in t.options:
                        t.choose('ok')
                        continue
                    opts=[o for o in t.request["options"] if o["id"].startswith("card:") and not o.get("selected")]
                    if helper:opts=[o for o in opts if o["card"]["name"]==helper]
                    t.choose(opts[0]["id"])
                assert permanent(t.own,name)['id']==source['id']
                main(t,turn+2*i)
            if target=="Echo" and accept:
                main(t,turn+4)
                assert permanent(t.own,name)['id']==source['id']
