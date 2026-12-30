"""Exercise both seat views and resolve each permanent from its actual printing."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _resolve
from pipeline_smoke import pay
from delta_static_protocol import colors


def check(name, spec):
    land = 'Mana Confluence'
    prerequisite = name in ('Hewed Stone Retainers', 'Gigastorm Titan')
    pool = {name: 10, land: 32, 'Memnite': 18} if prerequisite else {name: 12, land: 48}
    with table(pool, 1, life=52) as t:
        card = next(c for c in t.own['hand'] if c['name'] == name)
        assert card["printingKey"] == KEYS[name]
        cost = colors(card)
        if name == 'Gigastorm Titan':
            cost = cost[3:]
        elif name == 'Shadow of Mortality':
            cost = ['B','B'] + ['G']*6
        for j in range(len(cost)):
            main(t, 1 + 2*j)
            t.use('hand', land)
        if prerequisite:
            _resolve(t, 'Memnite', t.use('hand', 'Memnite'))
        pay(t, cost)
        _resolve(t, name, t.use('hand', name))
        for view in t.frame['views']:
            assert any(c['name'] == name and c['printingKey'] == KEYS[name]
                       for c in view['players'][0]['battlefield'])
