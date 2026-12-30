"""Drive both seats through actual casts and check printing identity on both stacks."""
from delta_spell_protocol import LAND, ROCK, MOTH, advance, mana_colors, main
from evasion_smoke import play_other
from land_smoke import KEYS, table
from pipeline_smoke import pay


RESPONSE={11336,11717,11753,11792,11891,11983}
ATTACK={11269,11290,11325,11807}
ALLY={11206,11369,11376,11401,11435,11453,11570,11634,11797,11802,11825,11826,12009,12012,12030}
GRAVE={11241,11268,11297,11372,11413,11470,11701,11706,11755}
EXILE={11260,11264,11401,11705,11755,11788,11954}


def resolve(t,name,i):
    seen=False
    for _ in range(160):
        if any(c['kind']=='spell' and c['source']['name']==name for c in t.view['stackItems']):
            for v in t.frame['views']:
                assert any(c['kind']=='spell' and c['source']['printingKey']==KEYS[name] for c in v['stackItems'])
            if not seen:before=t.own['libraryCount']
            seen=True
        elif seen and not t.view['stackCount'] and t.request['kind']=='InputPassPriority':
            for v in t.frame['views']:
                actor=v['players'][0]
                if i==11260:assert actor['libraryCount']==before+1
                elif i in EXILE:assert any(c['printingKey']==KEYS[name] for c in actor['exileCards'])
                else:assert name in actor['graveyard'],name
            return
        if t.request['kind']=='AssignAmount' and 'confirm-amount' in t.options:
            t.choose('confirm-amount')
        else:advance(t,i)
    raise AssertionError((name,t.request['kind'],t.options))


def check(name,spec):
    import orbit_profiles
    i=orbit_profiles.cases()[name]['seq']
    assert (spec['fixture'],spec['lane'])==(i,'spell')
    helper={11241:'Changeling Outcast',11755:'Divination',11797:"Tormod's Crypt"}.get(i,ROCK)
    pool={name:10,helper:6,LAND:44} if i in ALLY|GRAVE|{11200} else {name:12,LAND:48}
    foe=ROCK if i in ATTACK else MOTH
    other_land=None
    if i in RESPONSE:foe='Shock';other_land='Mountain'
    if i in (11368,11380):foe='Glorious Anthem';other_land='Plains'
    if i in (11829,11929):foe='Forest'
    if i==11791:foe='Divination';other_land='Island'
    other={other_land:36,foe:24} if other_land else {foe:60}
    with table(pool,1,life=40,opponent=other) as t:
        card=next(c for c in t.own['hand'] if c['name']==name)
        assert card['printingKey']==KEYS[name]
        colors=mana_colors(card,1)
        if i in ALLY:
            t.use('hand',helper)
            main(t,1)
        turns=max(len(colors),4 if other_land else 1)
        for j in range(turns):
            main(t,2*j+1)
            t.use('hand',LAND)
            t.forward(lambda:t.seat==2 and t.view['turn']==2*j+2 and t.view['phase']=='MAIN1')
            if other_land and j<4:play_other(t,other_land)
            if j+1==turns:
                if i in RESPONSE:
                    play_other(t,foe)
                    t.choose('player:1')
                    t.forward(lambda:t.view['stackCount']==1 and t.seat==1)
                    pay(t,colors)
                    t.use('hand',name)
                    return resolve(t,name,i)
                if i==11791:continue
                for _ in range(3 if i in (11545,11546) else 2 if i in (11245,11636,11814) else 1):
                    play_other(t,foe)
                    t.forward(lambda:t.seat==2 and not t.view['stackCount'])
        turn=2*turns+1
        main(t,turn)
        if i in GRAVE:
            count=1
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
        if i in ATTACK:
            t.forward(lambda:t.seat==2 and t.request['kind']=='InputAttack')
            t.choose('attack-all')
            t.choose('ok')
            t.forward(lambda:t.seat==1)
        if i==12012:
            t.forward(lambda:t.seat==1 and t.request['kind']=='InputAttack')
            t.choose('attack-all')
            t.choose('ok')
            t.forward(lambda:t.seat==1 and t.view['phase']=='MAIN2')
        pay(t,colors)
        assert t.use('hand',name)['id']==card['id']
        resolve(t,name,i)
