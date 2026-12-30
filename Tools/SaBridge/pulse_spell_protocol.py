"""Drive both seats through actual casts and check printing identity on both stacks."""
from delta_spell_protocol import LAND, ROCK, MOTH, advance, mana_colors, main
from evasion_smoke import play_other
from land_smoke import KEYS, table
from pipeline_smoke import pay


DIVIDED={10868:3,10872:0,10910:2,10913:3,10951:2}
DESTINATION={10878,10899,10908,10947,10987}


def resolve(t,name,i):
    seen=False
    selected=0
    adjusted=False
    destination=False
    for _ in range(100):
        if any(c['kind']=='spell' and c['source']['name']==name for c in t.view['stackItems']):
            for v in t.frame['views']:
                assert any(c['kind']=='spell' and c['source']['printingKey']==KEYS[name]
                           for c in v['stackItems'])
            seen=True
        elif seen and not t.view['stackCount'] and t.request['kind']=='InputPassPriority':
            for v in t.frame['views']:
                assert name in v['players'][0]['graveyard'],name
            if i in DIVIDED:
                assert adjusted and selected==2
                for v in t.frame['views']:
                    left=[c['name'] for c in v['players'][1]['battlefield']]
                    assert left==([MOTH] if i in (10868,10951) else []),left
            if i in DESTINATION:assert destination
            return
        if not adjusted and i in DIVIDED:
            if t.request['kind']=='dialog' and 'X' in t.request['message']:
                t.choose(f'choice:{DIVIDED[i]}')
                continue
            if t.request['kind']=='InputSelectTargets':
                if selected==0:
                    # Meteor Swarm has exactly X targets. The other four say any number.
                    assert ('ok' in t.options)==(i!=10910),t.options
                if selected<2:
                    target=next(k for k in t.options if k.startswith('card:'))
                    t.choose(target)
                    selected+=1
                else:t.choose('ok')
                continue
            if t.request['kind']=='AssignAmount':
                t.choose('amount-sub:0')
                assert 'confirm-amount' not in t.options
                t.choose('amount-add:1')
                t.choose('confirm-amount')
                adjusted=True
                continue
        if i in DESTINATION and t.request['kind']=='dialog':
            assert set(t.options.values())=={'置于牌库顶','置于牌库底'}
            t.choose('choice:1')
            destination=True
            continue
        advance(t,i)
    raise AssertionError((name,t.request['kind'],t.options))


def check(name,spec):
    import pulse_profiles
    i=pulse_profiles.cases()[name]['seq']
    assert (spec['fixture'],spec['lane'])==(i,'spell')
    helper=ROCK
    ally={10840,10842,10867,10891,10897,10909,10915,10916,10933,10957,10959,10986,10989}
    grave={10919,10932}
    pool={name:10,helper:6,LAND:44} if i in ally|grave else {name:12,LAND:48}
    foe=ROCK if i in (10850,10886,10913,10935,10994) else MOTH
    other_land=None
    if i in (10824,10873,10904,10922):
        foe='Glorious Anthem'
        other_land='Plains'
    if i in (10889,10987):
        foe='Wind Drake' if i==10889 else 'Raging Goblin'
        other_land='Island' if i==10889 else 'Mountain'
    if i in (10825,10948):foe='Snow-Covered Forest'
    if i in (10917,10927,10974):foe='Forest'
    if i==10973:foe='Shinka, the Bloodsoaked Keep'
    if i==10954:foe='Raging Goblin';other_land='Mountain'
    if i==10972:foe='Short Sword';other_land='Plains'
    if i==10874:foe='Rumbling Baloth';other_land='Forest'
    other={other_land:36,foe:24} if other_land else {foe:60}
    if i==10932:pool={name:10,helper:14,LAND:36}
    if i==10934:other={ROCK:30,MOTH:30}
    reserve={'Eldrazi Devastator':1} if i==10993 else None
    with table(pool,1,life=5 if i==10874 else 40,opponent=other,reserve=reserve) as t:
        card=next(c for c in t.own['hand'] if c['name']==name)
        assert card['printingKey']==KEYS[name]
        colors=mana_colors(card,DIVIDED.get(i,1))
        if i==10936:colors=['B']*len(colors)
        if i in ally:
            t.use('hand',helper)
            main(t,1)
        turns=max(len(colors),4 if other_land else 1)
        for j in range(turns):
            main(t,2*j+1)
            t.use('hand',LAND)
            t.forward(lambda:t.seat==2 and t.view['turn']==2*j+2 and t.view['phase']=='MAIN1')
            if other_land and j<4:play_other(t,other_land)
            if j+1==turns:
                if i==10934:
                    play_other(t,ROCK)
                    t.forward(lambda:t.seat==2 and not t.view['stackCount'])
                for _ in range(6 if i==10826 else 2 if i in DIVIDED or i in (10840,10869,10871,10875,10898,10938,10950,10964,10967) else 1):
                    play_other(t,foe)
                    t.forward(lambda:t.seat==2 and not t.view['stackCount'])
        turn=2*turns+1
        main(t,turn)
        if i in grave:
            count=2 if i==10932 else 1
            for _ in range(240):
                if t.own['graveyard'].count(helper)>=count:break
                if t.seat==1 and t.request['kind']=='InputSelectCardsFromList':
                    use=next((c for c in t.own['hand'] if c['name']==helper and f"card:{c['id']}" in t.options),None)
                    if use and 'confirm-cards' not in t.options and 'ok' not in t.options:
                        t.choose(f"card:{use['id']}")
                        continue
                advance(t,i)
            assert t.own['graveyard'].count(helper)>=count
            turn=t.view['turn']+1
            main(t,turn)
        if i in (10850,10886,10913,10935,10994):
            t.forward(lambda:t.seat==2 and t.request['kind']=='InputAttack')
            t.choose('attack-all')
            t.choose('ok')
            t.forward(lambda:t.seat==1)
        if i==10854:t.forward(lambda:t.seat==1 and t.view['turn']==turn+1 and t.view['phase']=='MAIN1')
        if i==10840:
            t.forward(lambda:t.seat==1 and t.request['kind']=='InputAttack')
            t.choose('attack-all')
            t.choose('ok')
            t.forward(lambda:t.request['kind']=='InputBlock')
            blocks=[k for k in t.options if k.startswith('block:')]
            assert len(blocks)==2
            for k in blocks:t.choose(k)
            t.choose('ok')
            t.forward(lambda:t.seat==1 and t.request['kind']=='InputPassPriority')
        if i==10905:t.forward(lambda:t.seat==1 and t.view['phase']=='END_OF_TURN')
        pay(t,colors)
        assert t.use('hand',name)['id']==card['id']
        resolve(t,name,i)
