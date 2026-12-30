"""Two-seat cast, payment and permanent checks for the static profiles."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _resolve, _advance
from pipeline_smoke import pay
from delta_static_protocol import colors
import solar_profiles


def check(name, spec):
    i = solar_profiles.cases()[name]['idx']
    land = 'Mana Confluence'
    helper = 'Ornithopter' if i in (0,9,10,20,25,30,36) else 'Memnite' if i in (13,95) else None
    pool = {name:10, land:32, helper:18} if helper else {name:12,land:48}
    with table(pool,1,life=55) as t:
        card=next(c for c in t.own['hand'] if c['name']==name)
        assert card['printingKey']==KEYS[name]
        cost=colors(card)
        for j in range(max(len(cost),1)):
            main(t,1+2*j)
            if cost:
                t.use('hand',land)
        if helper:
            _resolve(t,helper,t.use('hand',helper))
        pay(t,cost)
        if i in (13,95):
            # With no opposing permanents the Spirit is 0/0. World-Weary kills its host.
            t.use('hand',name)
            for _ in range(52):
                if not t.view['stackCount'] and t.request['kind']=='InputPassPriority' and name in t.own['graveyard']:
                    break
                _advance(t)
            for view in t.frame['views']:
                yard=view['players'][0]['graveyard']
                assert name in yard and (helper in yard)==(i==95), (name,yard)
            return
        _resolve(t,name,t.use('hand',name))
        for view in t.frame['views']:
            assert any(c['name']==name and c['printingKey']==card['printingKey']
                       for c in view['players'][0]['battlefield'])
