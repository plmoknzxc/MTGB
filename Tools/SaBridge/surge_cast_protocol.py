"""Exercise every surge spell on a two-human-seat wire with legal setup and payment."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana
_LAND = 'Mana Confluence'
_COUNTER = {16, 40, 58, 59, 68, 73, 76, 128, 133, 149, 151, 164, 171, 173, 177}
_GRAVE = {14, 41, 56, 62, 63, 87, 91, 119, 130, 147, 151, 152, 162}
_ENEMY = {
    0, 4, 5, 6, 15, 17, 18, 20, 28, 29, 35, 39, 42, 43, 49, 60, 51, 53, 57, 69, 70, 75, 78,
    79, 80, 83, 91, 93, 95, 98, 99, 100, 104, 106, 108, 110, 111, 112, 113, 114, 116, 120,
    121, 124, 125, 126, 129, 130, 134, 136, 137, 140, 141, 142, 143, 144, 146, 156, 157,
    158, 159, 160, 166, 168, 169, 170, 171, 172, 176, 178
}
_LAND_TARGET = {28, 33, 100, 101, 126, 144, 166, 168, 181}
_REBOUND = {11, 19, 30, 39, 44, 52, 60, 77, 96, 147}
_ALLY = {
    1, 4, 5, 7, 8, 9, 10, 11, 13, 18, 24, 25, 26, 30, 34, 36, 43, 46, 48, 52, 53, 55, 60,
    61, 65, 67, 70, 71, 72, 75, 78, 83, 89, 92, 97, 99, 102, 103, 104, 105, 107, 112, 122,
    129, 132, 135, 143, 145, 154, 157, 159, 161, 165, 169, 173, 179
}


def check(name, spec):
    from pipeline_smoke import pay
    s = spec['fixture'] - 3237
    assert spec['lane'] == 'cast' and 0 <= s < 182
    helper = 'Street Wraith' if s in _GRAVE else 'Gut Shot' if s == 60 else 'Memnite'
    pool = {name: 10, helper: 6, _LAND: 44}
    opp = {'Memnite': 60}
    if s in _LAND_TARGET:
        opp = {'Memnite': 30, 'Island': 30}
    if s == 73:
        opp = {'Island': 40, 'Divination': 20}
    if s in (93, 172):
        opp = {'Ornithopter': 60}
    with table(pool, 1, life=40, opponent=opp) as t:
        source = next((c for c in t.own['hand'] if c['name'] == name))
        assert source['printingKey'] == KEYS[name]
        if s in _GRAVE or s == 60 or s in _ALLY:
            t.use('hand', helper)
            for _ in range(20):
                if not t.view['stackCount'] and t.request['kind'] == 'InputPassPriority':
                    break
                _advance(t)
            assert helper in t.own['graveyard'] or any((c['name'] == helper for c in t.own['battlefield']))
        colors = _mana(dict(source, manaCost=source['manaCost'].replace('{X}', '{2}')))
        for index in range(len(colors)):
            main(t, 1 + index * 2)
            t.use('hand', _LAND)
            if s == 73:
                t.forward(lambda: t.seat == 2 and t.view['turn'] == 2 + 2 * index and (t.view['phase'] == 'MAIN1'))
                play_other(t, 'Island')
        if s in _COUNTER | _ENEMY | _LAND_TARGET:
            turn = 2 * len(colors)
            t.forward(lambda: t.seat == 2 and t.view['turn'] == turn and (t.view['phase'] == 'MAIN1'))
            if s in _LAND_TARGET:
                play_other(t, 'Island')
            if s in _ENEMY:
                play_other(t, 'Ornithopter' if s in (93, 172) else 'Memnite')
                t.forward(lambda: t.seat == 2 and (not t.view['stackCount']))
            if s in _COUNTER:
                play_other(t, 'Divination' if s == 73 else 'Memnite')
                t.forward(lambda: t.seat == 1 and t.view['stackCount'])
            else:
                main(t, turn + 1)
        pay(t, colors)
        played = t.use('hand', name)
        assert played['id'] == source['id']
        seen = False
        for _ in range(90):
            if any((item['kind'] == 'spell' and item['source']['name'] == name for item in t.view['stackItems'])):
                for view in t.frame['views']:
                    assert any((item['kind'] == 'spell' and item['source']['printingKey'] == KEYS[name] for item in view['stackItems']))
                seen = True
            elif seen and (not t.view['stackCount']) and (t.request['kind'] == 'InputPassPriority'):
                if s in _REBOUND:
                    assert any((c['name'] == name for c in t.own['exileCards']))
                elif s in {117, 148}:
                    assert name in t.own['graveyard'] or any((c['name'] == name for c in t.own['hand']))
                else:
                    assert name in t.own['graveyard'], (name, t.own['graveyard'])
                if s in _COUNTER - {73}:
                    assert 'Memnite' in t.opp['graveyard']
                return
            if not seen and '{X}' in source['manaCost'] and ('2' in t.options.values()):
                t.choose(next((k for k, v in t.options.items() if v == '2')))
            elif 'confirm-amount' in t.options:
                t.choose('confirm-amount')
            elif t.request['kind'] == 'InputSelectTargets' and any((k.startswith('stack:') for k in t.options)):
                t.choose(next((k for k in t.options if k.startswith('stack:'))))
            else:
                _advance(t)
        raise AssertionError((name, t.request['kind'], t.options))
