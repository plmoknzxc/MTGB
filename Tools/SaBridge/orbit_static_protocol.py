"""Two-seat cast, payment and permanent checks for the static profiles."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _resolve
from pipeline_smoke import pay
from delta_static_protocol import colors
import orbit_profiles


def check(name, spec):
    i = orbit_profiles.cases()[name]['idx']
    land = 'Mana Confluence'
    helper = ('Glorious Anthem' if i==78 else 'Llanowar Elves' if i==82 else
              'Memnite' if i in (5,13,16,19,23,34,38,41,42,43,59,62,64,74,75,77,85) else None)
    pool = {name: 10, land: 32, helper: 18} if helper else {name: 12, land: 48}
    if i == 43:
        helper = 'Ornithopter'
        pool = {name:10,land:32,helper:18}
    if i == 56:
        pool = {name:10,land:32,'Shock':18}
    if i==34:
        pool = {name:10,land:22,'Ornithopter':12,'Shock':16}
        helper = 'Ornithopter'
    with table(pool, 1, life=52) as t:
        card = next(c for c in t.own['hand'] if c['name'] == name)
        assert card["printingKey"] == KEYS[name]
        cost = colors(card)
        if i==56:
            main(t,1)
            t.use('hand', land)
            pay(t,['R'])
            shock=t.use('hand','Shock')
            t.choose('player:2')
            _resolve(t,'Shock',shock)
            main(t,3)
        more = 3 if i==78 else 1 if i in (82,34) else 0
        for j in range(max(len(cost)+more,4 if i==69 else 0)):
            main(t, (3 if i==56 else 1) + 2*j)
            t.use('hand', land)
        if helper:
            if more and i!=34:
                pay(t,['G'] if i==82 else ['W','W','G'])
            _resolve(t,helper,t.use('hand',helper))
        if i==34:
            pay(t,['R'])
            shock=t.use('hand','Shock')
            obj=next(c for c in t.own['battlefield'] if c['name']==helper)
            t.choose('card:'+str(obj['id']))
            _resolve(t,'Shock',shock)
        pay(t,cost)
        _resolve(t,name,t.use('hand',name))
        for view in t.frame['views']:
            assert any(c['name']==name and c['printingKey']==card['printingKey']
                       for c in view['players'][0]['battlefield'])
