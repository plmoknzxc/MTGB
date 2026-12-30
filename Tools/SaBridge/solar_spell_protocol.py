"""Exercise real casts and both seats' stack and zone identities in batch 201."""
from delta_spell_protocol import LAND, ROCK, MOTH, advance, mana_colors, main
from evasion_smoke import play_other
from land_smoke import KEYS, table
from pipeline_smoke import pay


ATTACK = {12075, 12076, 12496, 12497, 12498}
ALLY = {12090, 12111, 12130, 12186, 12280, 12369, 12370, 12372, 12374, 12375, 12514, 12515, 12520, 12521, 12585, 12605}
GRAVE = {12128, 12175, 12272, 12674, 12675}
EXILE = {12256, 12675}


def resolve(t, name, i):
    seen = False
    followup = False
    for _ in range(160):
        if any(c['kind']=='spell' and c['source']['name']==name for c in t.view['stackItems']):
            for v in t.frame['views']:
                assert any(c['kind']=='spell' and c['source']['printingKey']==KEYS[name] for c in v['stackItems'])
            seen = True
        elif seen and not t.view['stackCount'] and t.request['kind']=='InputPassPriority':
            if i in (12207, 12208, 12256):
                assert followup, name
            for v in t.frame['views']:
                actor = v['players'][0]
                zone = 'exileCards' if i in EXILE else 'graveyardCards'
                assert any(c['printingKey']==KEYS[name] for c in actor[zone]), name
            return
        if i == 12208 and '白色、蓝色' in t.options.values():
            assert len(t.options) == len(set(t.options.values())) == 31
            followup = True
            t.choose(next(k for k,v in t.options.items() if v == '白色、蓝色'))
        elif i == 12256 and t.request['kind']=='InputSelectCardsFromList':
            source = t.request['sourceCard']
            assert source['zone']=='Exile' and source['printingKey']==KEYS[name]
            assert all(any(c['id']==source['id'] for c in v['players'][0]['exileCards']) for v in t.frame['views'])
            followup = True
            advance(t,i)
        elif i == 12207 and t.request['kind']=='InputSelectCardsFromList':
            options = [o for o in t.request['options'] if o['id'].startswith('card:')]
            if t.seat == 2:
                followup = True
                assert t.request['minCount'] == t.request['maxCount'] == 1
                assert all(c['card']['name'] in (name, LAND) for c in options)
                if not any(c.get('selected') for c in options):
                    assert sorted(c['card']['name'] for c in options) == sorted([name, name, LAND])
                    t.choose(next(c['id'] for c in options if c['card']['name']==LAND))
                    continue
            else:
                assert t.request['minCount'] == t.request['maxCount'] == 3
                if not any(c.get('selected') for c in options):
                    t.choose(next(c['id'] for c in options if c['card']['name']==LAND))
                    continue
            if sum(bool(o.get('selected')) for o in options)==t.request['maxCount'] and 'confirm-cards' in t.options:
                t.choose('confirm-cards')
            else:
                t.choose(next(o['id'] for o in options if not o.get('selected')))
        elif t.request['kind']=='AssignAmount' and 'confirm-amount' in t.options:
            t.choose('confirm-amount')
        else:
            advance(t,i)
    raise AssertionError((name,t.request['kind'],t.options))


def check(name,spec):
    import solar_profiles
    i=solar_profiles.cases()[name]['seq']
    assert (spec['fixture'],spec['lane'])==(i,'spell')
    helper={12130:'Runeclaw Bear',12150:'Runeclaw Bear',12175:'Isamaru, Hound of Konda'}.get(i,ROCK)
    pool={name:10,helper:6,LAND:44} if i in ALLY|GRAVE|{12150} else {name:12,LAND:48}
    foe = ROCK if i in ATTACK else MOTH
    other_land=None
    if i in (12091,12092,12243):foe='Shock';other_land='Mountain'
    if i in (12526,12598,12599):foe='Forest'
    if i==12271:foe='Changeling Outcast';other_land='Swamp'
    if i==12158:foe=ROCK
    other={other_land:36,foe:24} if other_land else {foe:60}
    with table(pool,1,life=40,opponent=other) as t:
        card=next(c for c in t.own['hand'] if c['name']==name)
        assert card['printingKey']==KEYS[name]
        colors=mana_colors(card,1)
        if i in ALLY and helper==ROCK:
            t.use('hand',helper)
            main(t,1)
        turns=max(len(colors),4 if other_land else 1)
        for j in range(turns):
            main(t,2*j+1)
            t.use('hand',LAND)
            if i==12130 and j==1:
                pay(t,['G','G'])
                t.use('hand',helper)
                main(t,2*j+1)
            t.forward(lambda:t.seat==2 and t.view['turn']==2*j+2 and t.view['phase']=='MAIN1')
            if other_land and j<4:play_other(t,other_land)
            if j+1==turns:
                play_other(t,foe)
                if foe=='Shock': t.choose('player:1')
                if i in (12150,12243):
                    t.forward(lambda:t.view['stackCount']==1 and t.seat==1)
                    pay(t,colors)
                    assert t.use('hand',name)['id']==card['id']
                    return resolve(t,name,i)
                t.forward(lambda:t.seat==2 and not t.view['stackCount'])
                if i in (12060,12184,12294,12354,12666):
                    play_other(t,foe)
        turn=2*turns+1
        main(t,turn)
        if i in GRAVE:
            for _ in range(240):
                if helper in t.own['graveyard']:break
                if t.seat==1 and t.request['kind']=='InputSelectCardsFromList':
                    use=next((c for c in t.own['hand'] if c['name']==helper and f"card:{c['id']}" in t.options),None)
                    if use and 'confirm-cards' not in t.options and 'ok' not in t.options:
                        t.choose(f"card:{use['id']}")
                        continue
                advance(t,i)
            assert helper in t.own['graveyard']
            main(t,t.view['turn']+1)
        if i in ATTACK:
            t.forward(lambda:t.seat==2 and t.request['kind']=='InputAttack')
            t.choose('attack-all')
            t.choose('ok')
            t.forward(lambda:t.seat==1)
        pay(t,colors)
        assert t.use('hand',name)['id']==card['id']
        resolve(t,name,i)
