"""Replay activated permanents on a real two-seat game with printing checks."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from wave_protocol import _advance, _mana, _resolve


def _finish(t, name, source, activate):
    seen = False
    for _ in range(65):
        if any(s['source']['name'] == name for s in t.view['stackItems']):
            for v in t.frame['views']:
                assert any(s['source']['printingKey'] == source['printingKey'] for s in v['stackItems'])
            seen = True
        elif not t.view['stackCount'] and t.request['kind'] == 'InputPassPriority':
            if not activate:
                assert seen or source['land']
                assert permanent(t.own, name)['printingKey'] == source['printingKey']
            return seen
        if t.request['kind'] == 'InputSelectTargets':
            candidate = next((v['id'] for v in t.request['options'] if v.get('card', {}).get('name') == 'Memnite'), None)
            if candidate:
                t.choose(candidate)
                continue
        _advance(t)
    raise AssertionError((name, t.request['kind'], t.options))


def check(name, spec):
    from pipeline_smoke import pay
    assert spec['lane'] == 'tap'
    seq = spec['fixture']
    # Frozen fixture numbers 3000..3080 are nonlands, 3200..3236 lands.
    assert 3000 <= seq <= 3080 or 3200 <= seq <= 3236
    i = seq - 3000 if seq < 3200 else 81 + seq - 3200
    land = "Mana Confluence"
    helper = {
        6: "Endless One", 13: "Forest", 30: "Snow-Covered Forest",
        38: "Ornithopter", 40: "Bone Saw", 63: "Bad Moon",
        74: "Endless One", 111: "Elite Vanguard",
    }.get(i, "Memnite")
    pool = {name: 12, helper: 12, land: 36}
    opp = {12: {"Memnite": 60}, 16: {"Endless One": 60}, 33: {"Endless One": 60}, 52: {"Endless One": 60}}.get(i)
    with table(pool, 1, life=50, opponent=opp) as t:
        card = next(c for c in t.own['hand'] if c['name'] == name)
        assert card['printingKey'] == KEYS[name]
        if helper in ("Memnite", "Ornithopter", "Bone Saw"):
            _resolve(t, helper, t.use("hand", helper))
        elif i in (6, 74):
            t.use("hand", helper)
            t.choose(next(k for k, v in t.options.items() if v == "0"))
            main(t, 1)
            assert helper in t.own['graveyard']
        if opp:
            t.forward(lambda: t.seat == 2 and t.view['turn'] == 2 and t.view['phase'] == 'MAIN1')
            for _ in range(1 if i == 12 else 2):
                c = next(c for c in t.frame['views'][1]['players'][1]['hand'] if c['name'] in opp)
                t.choose('card:'+str(c['id']))
                if i != 12:
                    t.choose(next(k for k, v in t.options.items() if v == '0'))
                t.forward(lambda: t.seat == 2 and not t.view['stackCount'])
            if i != 12:
                assert len(t.opp['graveyard']) == 2
            main(t, 3)
        start = t.view['turn']
        if not card["land"]:
            colors = _mana(dict(card, manaCost=card["manaCost"].replace("{X}", "{2}")))
            for j in range(len(colors) + (2 if i in (11, 69) else 0)):
                main(t, start + 2*j)
                t.use('hand', land)
            pay(t, colors)
        else:
            main(t, 1)
        t.use('hand', name)
        if i == 26:
            t.choose(next(k for k, v in t.options.items() if v == '2'))
        if i in (0, 103, 114) and t.request["kind"] == "dialog":
            t.choose("choice:0")
        _finish(t, name, card, False)
        _activate(t, name, card, i, helper)


def _activate(t, name, card, i, helper):
    from pipeline_smoke import pay
    turn = t.view["turn"] + 2
    if i == 117:
        turn += 2
    if i not in (11, 69):
        main(t, turn)
    if i == 63:
        pay(t, 'GB')
        _resolve(t, helper, t.use("hand", helper))
    if i in (13, 30):
        t.use('hand', helper)
    # Use green mana for generic costs. The SA engine suite exercises the other modes.
    costs = {12: "G", 63: "G", 74: "GGG", 0: "B", 5: "GW", 6: "B", 7: "GR", 9: "B", 10: "GG", 11: "GG", 20: "GG", 21: "GG", 22: "W",
           24: "G", 26: "GG", 27: "B", 28: "GGGGR", 31: "W", 32: "U", 34: "GR", 36: "GGG",
           39: "G", 42: "R", 43: "G", 44: "GG", 47: "GG", 48: "GR", 49: "G", 50: "G", 51: "G",
           53: "U", 55: "GG", 56: "GB", 57: "U", 59: "GB", 61: "B", 62: "GU", 65: "U", 67: "GR",
           68: "W", 69: "GG", 71: "GGR", 72: "GGR", 73: "GR", 75: "GGGGW", 76: "G", 79: "G", 80: "G"}
    cost = costs.get(i, "")
    for _ in range(5):
        if sum(c["name"] == "Mana Confluence" and not c["tapped"] for c in t.own["battlefield"]) >= len(cost):
            break
        t.use("hand", "Mana Confluence")
        main(t, t.view['turn']+2)
    pay(t, cost)
    before = t.own
    if i == 33:
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose(next(k for k in t.options if k.startswith("attack:" + str(permanent(t.own, "Memnite")["id"]) + ":")))
        t.choose("ok")
    t.use('battlefield', name)
    if t.request['kind'] == 'dialog' and t.request['message'] == 'getAbilityToPlay':
        opts = [k for k in t.options if k.startswith('choice:')]
        # Land activations have their own mana option after the regular abilities.
        key = opts[-1] if card['land'] or i in {25, 35, 58, 64} else opts[0]
        t.choose(key)
    seen = _finish(t, name, card, True)
    assert seen or t.own['manaPool'] != before['manaPool'], (name, t.options)

