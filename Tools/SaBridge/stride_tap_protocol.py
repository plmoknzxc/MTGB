"""Replay the printed spell and entry decisions on both network seats."""
from land_smoke import KEYS, table
from static_smoke import permanent
from wave_protocol import _advance, _mana, _resolve


def _next(t):
    if "attack-all" in t.options and "ok" not in t.options:
        t.choose("attack-all")
    elif t.request['kind'] == "InputSelectCardsFromList" and "confirm-cards" not in t.options:
        t.choose(next(o['id'] for o in t.request['options'] if not o.get('selected') and o['id'] != 'cancel'))
    else:
        _advance(t)


def _main(t, turn):
    for _ in range(170):
        if (t.seat == 1 and t.view["turn"] >= turn and t.view["turn"] % 2 and
                t.view["phase"] == "MAIN1" and not t.view["stackCount"] and
                t.request["kind"] == "InputPassPriority"):
            return
        _next(t)
    raise AssertionError((turn,t.options))


def check(name,spec):
    from pipeline_smoke import pay
    assert spec["lane"]=="tap"
    i=spec['fixture']
    land="Mana Confluence"
    pool={name:12,"Memnite":12,land:36}
    with table(pool,1,life=90) as t:
        _resolve(t, "Memnite", t.use("hand","Memnite"))
        hand=next(c for c in t.own['hand'] if c['name']==name)
        assert hand['printingKey']==KEYS[name]
        colors=_mana(hand)
        for j in range(len(colors)):
            _main(t,1+2*j)
            t.use("hand",land)
        pay(t,colors)
        t.use("hand",name)
        seen=False
        for _ in range(64):
            if any(x['source']['name']==name for x in t.view['stackItems']):
                for view in t.frame['views']:
                    assert any(x['source']['printingKey']==hand['printingKey'] for x in view['stackItems'])
                seen=True
            elif not t.view["stackCount"] and t.request["kind"]=="InputPassPriority":
                assert seen and permanent(t.own,name)['printingKey']==hand['printingKey']
                break
            _next(t)
        else:
            raise AssertionError((name,t.request["kind"],t.options))

