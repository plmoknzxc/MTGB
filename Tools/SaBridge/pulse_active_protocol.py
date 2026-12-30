"""Resolve each printed permanent and verify its identity on both seats."""
from land_smoke import KEYS, table
from static_smoke import permanent
from stride_tap_protocol import _next, _main
from wave_protocol import _mana, _resolve
from pipeline_smoke import pay


def _land_targets(t, name, payment, untap):
    """Choose two lands on the board, reject a duplicate and verify both public views."""
    for _ in range(15):
        _main(t, t.view["turn"] + 2)
        if any(c["name"] == "Mana Confluence" for c in t.own["hand"]):
            t.use("hand", "Mana Confluence")
        lands = [c for c in t.own["battlefield"] if c["name"] == "Mana Confluence"]
        if len(lands) >= len(payment) + (0 if untap else 2):
            break
    else:
        raise AssertionError(name)
    pay(t, payment)
    choices = [c["id"] for c in t.own["battlefield"]
               if c["name"] == "Mana Confluence" and c["tapped"] == untap][:2]
    assert len(choices) == 2
    t.use("battlefield", name)
    t.choose("choice:0")
    for cid in choices:
        assert t.request["kind"] == "InputSelectTargets"
        t.choose("card:" + str(cid))
        assert "card:" + str(cid) not in t.options
        t.choose("card:" + str(cid), reject=True)
    assert "X = 2" in t.options["ok"]
    t.choose("ok")
    for view in t.frame["views"]:
        assert any(x["source"]["printingKey"] == KEYS[name] for x in view["stackItems"])
    t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
    for view in t.frame["views"]:
        field = view["players"][0]["battlefield"]
        remaining = [c for c in field if c["id"] in choices]
        if name == "Orcish Settlers":
            assert not remaining
        else:
            assert len(remaining) == 2 and all(c["tapped"] != untap for c in remaining)


LAND_PAYMENTS = {
    "Candelabra of Tawnos": ("UU", True),
    "Magus of the Candelabra": ("UU", True),
    "Mishra's Helix": ("UU", False),
    "Floodwater Dam": ("UUUUU", False),
    "Orcish Settlers": ("RUUUU", False),
}


def _counter_payment(t, name, body):
    """Remove two counters from one creature, and weaken a different creature."""
    for _ in range(12):
        _main(t, t.view["turn"] + 2)
        if any(c["name"] == "Mana Confluence" for c in t.own["hand"]):
            t.use("hand", "Mana Confluence")
        if (sum(c["name"] == "Mana Confluence" for c in t.own["battlefield"]) >= 5
                and any(c["name"] == body for c in t.own["hand"])):
            pay(t, "UUUUU")
            _resolve(t, body, t.use("hand", body))
            if sum(c["name"] == body for c in t.own["battlefield"]) == 2:
                break
    else:
        raise AssertionError(body)
    _main(t, t.view["turn"] + 2)
    pay(t, "B")
    target, payer = [c["id"] for c in t.own["battlefield"] if c["name"] == body]
    # Cancel a fully allocated cost. No fourth counter is offered and no
    # counters are spent until the controller confirms the activation.
    t.use("battlefield", name)
    t.choose("choice:0")
    t.choose("card:" + str(target))
    for _ in range(3):
        t.choose("card:" + str(payer))
    t.choose("card:" + str(payer), reject=True)
    t.choose("cancel")
    assert t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]
    assert all(c["power"] == 3 for c in t.own["battlefield"] if c["name"] == body)
    t.use("battlefield", name)
    t.choose("choice:0")
    for oid in (target, payer, payer):
        t.choose("card:" + str(oid))
    assert "2" in t.options["ok"]
    t.choose("ok")
    for view in t.frame["views"]:
        assert any(x["source"]["printingKey"] == KEYS[name] for x in view["stackItems"])
        field = {c["id"]: c for c in view["players"][0]["battlefield"]}
        assert field[target]["power"] == 3 and field[payer]["power"] == 1
    t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
    for view in t.frame["views"]:
        field = {c["id"]: c for c in view["players"][0]["battlefield"]}
        assert field[target]["power"] == 1 and field[payer]["power"] == 1
        assert field[target]["counters"][0]["count"] == 3
        assert field[payer]["counters"][0]["count"] == 1


def _opponent_hand_cost(t, name):
    for _ in range(12):
        _main(t, t.view["turn"] + 2)
        if any(c["name"] == "Mana Confluence" for c in t.own["hand"]):
            t.use("hand", "Mana Confluence")
        count = t.opp["handCount"]
        if sum(c["name"] == "Mana Confluence" for c in t.own["battlefield"]) >= count:
            break
    else:
        raise AssertionError(name)
    before = t.own["handCount"]
    pay(t, "U" * count)
    t.use("battlefield", name)
    t.choose("choice:0")
    assert set(t.options) == {"cancel", f"choice:{count}"}
    t.choose(f"choice:{count-1}", reject=True)
    t.choose(f"choice:{count}")
    for view in t.frame["views"]:
        assert any(x["source"]["printingKey"] == KEYS[name] for x in view["stackItems"])
    t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
    for view in t.frame["views"]:
        assert view["players"][0]["handCount"] == before + 1


def check(name, spec):
    assert spec["lane"] == "active"
    land = "Mana Confluence"
    counters = name == "Retribution of the Ancients"
    body = "Arcbound Bruiser" if counters else "Memnite"
    pool = {name: 12, body: 12, land: 36}
    with table(pool, 1, life=90) as t:
        if not counters:
            _resolve(t, body, t.use("hand", body))
        hand = next(c for c in t.own["hand"] if c["name"] == name)
        assert hand["printingKey"] == KEYS[name]
        assert not hand["land"] and len(t.frame["views"]) == 2
        colors = _mana(hand)
        for j in range(len(colors)):
            _main(t, 1 + 2 * j)
            t.use("hand", land)
        pay(t, colors)
        t.use("hand", name)
        seen = False
        for _ in range(64):
            if any(x["source"]["name"] == name for x in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(x["source"]["printingKey"] == hand["printingKey"]
                               for x in view["stackItems"])
                seen = True
            elif not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                assert seen
                for view in t.frame["views"]:
                    assert permanent(view["players"][0], name)["printingKey"] == hand["printingKey"]
                if name in LAND_PAYMENTS:
                    _land_targets(t, name, *LAND_PAYMENTS[name])
                if counters:
                    _counter_payment(t, name, body)
                if name == "Bargaining Table":
                    _opponent_hand_cost(t, name)
                return
            _next(t)
        raise AssertionError((name, t.request["kind"], t.options))
