"""Bind each casting face to the physical copy, on the stack and after resolution."""
import re

from land_smoke import KEYS, table

_LAND = 'Mana Confluence'
# Face costs are frozen independently of the runtime preview.
_COST = {
    0: ('3UU', '1U'), 3: ('1GG', '3UU'), 7: ('2R', '4R'), 8: ('2G', '2BB'),
    10: ('U', '2RRGG'), 11: ('2U', '1U'), 12: ('2B', '3BRG'), 13: ('2B', 'B'),
    15: ('1GG', 'WUBRG'), 16: ('1WBB', '6BR'), 18: ('1R', 'WW'), 20: ('1R', '2URW'),
    21: ('2WW', '1W'), 60: ('6UU', '2GG'), 61: ('1W', '3GWW'), 62: ('2G', '1UB'),
    64: ('2G', '2UU'), 65: ('1WU', '4WU'), 66: ('2GG', '1G'), 69: ('1BR', '3BR'),
    71: ('1WW', '4RR'), 72: ('1G', '3RGW'), 73: ('2W', '2RWW'), 74: ('1U', '1UBR'),
    77: ('2B', '3GG'), 78: ('1W', '1GWU'), 79: ('1R', '2W'), 80: ('2W', '3W'),
    81: ('2R', '4U'), 82: ('2W', '5BBB'), 83: ('1W', '2BB'), 86: ('3BB', '3B'),
    99: ('1U', '4UR'), 100: ('2RR', '1R'), 101: ('2UU', '1R'), 103: ('2U', '3RR'),
    104: ('B', '2GG'), 105: ('1B', '5BR'), 106: ('5', '3'),
}


def _face(c, row, side):
    assert c['name'] == row['faces'][side], c
    assert c['printingKey'] == KEYS[row['name']], c
    assert c.get('backFace', False) == bool(side), c
    assert c['stateName'] == ('Original', 'Backside')[side], c
    cost = ''.join('{' + x + '}' for x in _COST[row['dawn']][side])
    assert not c['land'] and c['manaCost'] == cost, (cost, c)
    assert re.search(r'[\u3400-\u9fff]', c['currentRules']), c
    return c['currentRules']


def _menu(t, row):
    c = t.use('hand', row['name'])
    r = t.request
    assert t.seat == t.first and r['kind'] == 'dialog' and r['message'] == '选择施放方式', r
    assert r['sourceCardId'] == c['id'] and r['sourceCard'] == c, r
    assert set(t.options) == {'choice:0', 'choice:1', 'cancel'}, t.options
    opts = [o for o in r['options'] if o['id'] != 'cancel']
    rules = []
    for side, o in enumerate(opts):
        assert o['id'] == f'choice:{side}' and o['faceKind'] == ('mdfc-front','mdfc-back')[side], o
        assert o['label'] == row['names'][side], o
        face = o['castingFace']
        assert face['id'] == c['id'] and face['zone'] == 'Hand' and face['originalName'] == row['name'], o
        rules.append(_face(face, row, side))
    assert rules[0] == _face(c, row, 0) and rules[0] != rules[1]
    return c['id'], rules


def _advance(t, ready):
    for _ in range(64):
        if ready():
            return
        usable = [o['id'] for o in t.request['options'] if not o.get('disabled')
                  and not o.get('selected') and o['id'] not in ('cancel','undo-mana','back')]
        assert usable, (t.request.get('kind'), t.options)
        key = next((k for k in ('ok','confirm-cards','no','choice:0','yes') if k in usable), usable[0])
        t.choose(key)
    raise AssertionError((t.request.get('kind'), t.options))


def _cast(name, row, side):
    index = row['dawn']
    need = max(sum(int(x) if x.isdigit() else 1 for x in cost) for cost in _COST[index])
    helper = index in (3, 82)
    deck = {name:12, 'Memnite':4, _LAND:44} if helper else {name:12, _LAND:48}
    with table(deck, side+1, life=40) as t:
        for turn in range(1, 2*need, 2):
            t.forward(lambda: t.seat == t.first and t.view['turn'] == turn and t.view['phase'] == 'MAIN1')
            t.use('hand', _LAND)
        if helper:
            t.use('hand', 'Memnite')
            t.forward(lambda: not t.view['stackCount'] and t.seat == t.first)
        before = t.own
        cid, rules = _menu(t, row)
        if index == 0:
            stale = t.request['requestId']
            t.choose('cancel')
            assert t.own == before
            assert _menu(t, row) == (cid, rules)
            t.choose(f'choice:{side}', reject=True, stale=stale)
        t.choose(f'choice:{side}')
        _advance(t, lambda: any(i['kind'] == 'spell' for i in t.view['stackItems']))
        assert len(t.frame['views']) == 2
        for view in t.frame['views']:
            spell, = [i for i in view['stackItems'] if i['kind'] == 'spell']
            source = spell['source']
            assert spell['castFrom'] == 'Hand' and source['id'] == cid, spell
            assert _face(source, row, side) == rules[side]
            assert source['zone'] == 'Stack' and spell['controllerSeat'] == t.first
            assert spell['description'] == rules[side], (name, side, spell['description'])
        _advance(t, lambda: t.request['kind']=='InputPassPriority' and not t.view['stackCount'])
        zone = 'battlefield'
        if side and index in (3,8,16,60,82,101,106):
            zone = 'graveyardCards'
        elif side and index in (18,77):
            zone = 'exileCards'
        state = side if zone == 'battlefield' else 0
        for view in t.frame['views']:
            player = view['players'][t.first-1]
            cards = [c for c in player[zone] if c['printingKey'] == KEYS[name]]
            assert cards, (zone, player[zone])
            for card in cards:
                assert _face(card, row, state) == rules[state]
                assert card['zone'] == {'battlefield':'Battlefield', 'graveyardCards':'Graveyard', 'exileCards':'Exile'}[zone]


def check(name, row, spec):
    assert row['name'] == name and row['group'] == 'modal_dfc' and row['dawn'] in _COST
    for side in (0, 1):
        _cast(name, row, side)
