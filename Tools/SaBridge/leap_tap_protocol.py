"""Both-seat views for activations after the candidate enters play."""
from land_smoke import KEYS, table
from static_smoke import permanent
from stride_tap_protocol import _next, _main, check as entry
from wave_protocol import _mana
from pipeline_smoke import pay

_LANDS = {"Krosan Verge", "High Market", "Blighted Woodland", "Kessig Wolf Run",
          "Forbidden Orchard", "Grim Backwoods", "Treasure Vault", "Zoetic Cavern",
          "Cascading Cataracts", "Aether Hub", "Castle Embereth", "Dust Bowl", "Haunted Fengraf"}


def check(name, spec):
    if name == "Lava Zombie":
        # It is the only red or black creature here and must bounce itself.
        with table({name: 12, "Memnite": 12, "Mana Confluence": 36}, 1, life=90) as t:
            hand=next(c for c in t.own['hand'] if c['name']==name)
            colors=_mana(hand)
            for j in range(len(colors)):
                _main(t,1+2*j)
                t.use("hand","Mana Confluence")
            pay(t,colors)
            count=t.own['handCount']
            t.use("hand",name)
            seen=False
            for _ in range(32):
                if any(x["name"]==name for x in t.own["battlefield"]):
                    seen=True
                    assert permanent(t.own,name)["printingKey"]==KEYS[name]
                elif seen and not t.view["stackCount"] and t.request["kind"]=="InputPassPriority":
                    assert t.own['handCount']==count
                    assert any(c['printingKey']==KEYS[name] for c in t.own['hand'])
                    return
                _next(t)
            raise AssertionError((name,t.options))
    if name not in _LANDS:
        return entry(name, spec)
    with table({name: 12, "Memnite": 12, "Forest": 36}, 1, life=90) as t:
        t.use("hand", name)
        for _ in range(16):
            if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                assert permanent(t.own, name)["printingKey"] == KEYS[name]
                return
            _next(t)
        raise AssertionError((name, t.options))

