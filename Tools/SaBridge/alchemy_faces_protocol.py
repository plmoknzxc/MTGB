"""Exercise two live views of rebalanced transforming, modal and Adventure cards."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _resolve
import eclipse_modal_protocol as modal
import lunar_protocol

LAND = 'Mana Confluence'
DUAL = {1: ('3UU', '1U'), 63: ('2R', '4U')}
ADVENTURES = {5: ('WWWW','WW'), 24: ('GGGGGG','GGG'), 53: ('GGGG','GGG'), 85: ('UUUUU','UU'), 86: ('RRRR','RR')}


def _adventure(name, row):
    index = row['moon']
    front, spell = ADVENTURES[index]
    helper = {5:'Memnite', 24:'Ichor Wellspring'}.get(index)
    deck = {name:12, helper:12, LAND:36} if helper else {name:12, LAND:48}
    with table(deck, 1, life=50) as t:
        if index == 5:
            _resolve(t, helper, t.use('hand', helper))
        for j in range(len(front)):
            main(t, 2*j + 1)
            t.use('hand', LAND)
        if index == 24:
            pay(t, 'GG')
            t.use('hand', helper)
            modal._advance(t, lambda: t.request['kind'] == 'InputPassPriority' and
                           any(s['kind']=='trigger' and s['source']['name']==helper for s in t.view['stackItems']))
        pay(t, spell)
        card = t.use('hand', name)
        assert card['printingKey'] == KEYS[name] and 'choice:1' in t.options
        t.choose('choice:1')
        modal._advance(t, lambda: any(s['kind']=='spell' for s in t.view['stackItems']))
        for view in t.frame['views']:
            item, = [s for s in view['stackItems'] if s['kind']=='spell']
            source = item['source']
            assert item['castFrom'] == 'Hand' and item['controllerSeat'] == 1
            assert source['name'] == row['back'] and source['printingKey'] == KEYS[name]
            assert source['zone'] == 'Stack' and source['id'] == card['id']
            if index in (5,24):
                assert len(item['targets']) == 1
        modal._advance(t, lambda: not t.view['stackCount'] and t.request['kind']=='InputPassPriority')
        for view in t.frame['views']:
            exiled, = view['players'][0]['exileCards']
            assert exiled['name'] == name and exiled['printingKey'] == KEYS[name]
        main(t, 2*len(front) + 1)
        pay(t, front)
        t.use('exileCards', name)
        modal._advance(t, lambda: bool(t.view['stackCount']))
        for view in t.frame['views']:
            item, = view['stackItems']
            assert item['castFrom']=='Exile' and item['source']['name']==name
            assert item['source']['printingKey']==KEYS[name]
        modal._advance(t, lambda: not t.view['stackCount'] and t.request['kind']=='InputPassPriority')
        for view in t.frame['views']:
            player = view['players'][0]
            assert not player['exileCards']
            assert any(c['name']==name and c['printingKey']==KEYS[name] for c in player['battlefield'])


def check(name, row, spec):
    assert row['name'] == name == row['faces'][0] and KEYS[name] in row['printings']
    assert (row['seq'],row['lane']) == (spec['fixture'],spec['lane'])
    if row['group'] == 'Transform':
        return lunar_protocol.check(name,dict(spec,lane='trigger'))
    if row['group'] == 'Modal':
        # The historical cost table has integer keys. Use disjoint card names for these cases.
        modal._COST[name] = DUAL[row['moon']]
        for side in (0,1):
            modal._cast(name,dict(row,dawn=name),side)
        return
    assert row['group']=='Adventure'
    return _adventure(name,row)

