"""Real responses to an opposing stack or combat action for batch 205."""
from dawn_response import _setup, _opposing_turn, COMBAT, SHOCK, RESPONSE
from delta_spell_protocol import LAND, KEYS, table, pay, mana_colors
import lunar_protocol
from wave_protocol import _advance, _resolve
from static_smoke import main
from evasion_smoke import play_other


def _defense(t, land_turns=3):
    # Yare needs a creature on the defending side of a live attack.
    for turn in range(1, 2*land_turns, 2):
        main(t, turn)
        t.use("hand", LAND)
        if turn == 1:
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
        _opposing_turn(t, turn + 1)
        if turn < 5:
            play_other(t, "Forest")
        if turn == 3:
            play_other(t, "Runeclaw Bear")
    t.forward(lambda: t.seat == 2 and t.request["kind"] == "InputAttack")
    t.choose("attack-all")
    t.choose("ok")
    t.forward(lambda: t.seat == 1)
    assert any(c["attacking"] and c["name"] == "Runeclaw Bear" for c in t.opp["battlefield"])
    defender, = [c for c in t.own["battlefield"] if c["name"] == "Memnite"]
    return defender["id"]


def _suspend(name):
    for accept in (False, True):
        with table({name: 12, "Island": 48}, 1, life=40, opponent={"Runeclaw Bear": 60}) as t:
            for turn in (1, 3, 5):
                main(t, turn)
                t.use("hand", "Island")
            t.use("hand", name)
            assert "延缓 3" in t.options["choice:0"], t.options
            t.choose("cancel")
            assert not t.own["exileCards"]
            t.use("hand", name)
            t.choose("choice:0")
            assert not t.view["stackCount"]
            for step in range(1, 4):
                t.forward(lambda: t.view["stackCount"])
                assert t.view["turn"] == turn + 2 * step
                for view in t.frame["views"]:
                    ex, = view["players"][0]["exileCards"]
                    assert ex["printingKey"] == KEYS[name]
                    assert ex["counters"][0]["count"] == 4 - step
                    trigger, = view["stackItems"]
                    assert trigger["kind"] == "trigger" and trigger["source"]["zone"] == "Exile"
                    assert "计时指示物" in trigger["description"], trigger["description"]
                t.forward(lambda: not t.view["stackCount"] or "你可以施放" in t.view["stackItems"][0]["description"])
            t.forward(lambda: t.request["kind"] == "InputConfirm")
            assert t.seat == 1 and "延缓" in t.request["message"]
            if not accept:
                t.choose("no")
                main(t, turn + 6)
                ex, = t.own["exileCards"]
                assert not ex.get("counters") and ex["printingKey"] == KEYS[name]
                continue
            t.choose("yes")
            if t.request["kind"] == "InputSelectTargets":
                assert "player:1" not in t.options
                t.choose("player:2")
            for view in t.frame["views"]:
                spell, = view["stackItems"]
                assert spell["kind"] == "spell" and spell["castFrom"] == "Exile"
                assert spell["source"]["printingKey"] == KEYS[name]
            before = t.opp["libraryCount"]
            for _ in range(32):
                if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                    break
                if t.request["kind"] == "InputSelectCardsFromList" and not any(
                    x.get("selected") for x in t.request["options"]
                ):
                    t.choose(next(k for k in t.options if k.startswith("card:")))
                else:
                    _advance(t)
            assert not t.view["stackCount"]
            for view in t.frame["views"]:
                me, them = view["players"]
                assert not me["exileCards"] and name in me["graveyard"]
                assert any(c["printingKey"] == KEYS["Runeclaw Bear"] for c in me["battlefield"])
                assert them["libraryCount"] == before - 1


def _special(name):
    grave = name == "Skaab Ruinator"
    helper = {
        "Break the Spell": "Wild Growth",
        "Induce Despair": "Runeclaw Bear",
        "Skaab Ruinator": "Endless One",
        "Ad Nauseam": "Memnite",
    }[name]
    pool = {name: 12, helper: 24 if grave else 12, LAND: 24 if grave else 36}
    enemy = name == "Induce Despair"
    with table(pool, 1, life=60, opponent={"Memnite": 60} if enemy else None) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        cost = mana_colors(card, 0)
        for turn in range(1, 25, 2):
            main(t, turn)
            if sum(c["name"] == LAND for c in t.own["battlefield"]) < len(cost) + (helper == "Wild Growth"):
                if any(c["name"] == LAND for c in t.own["hand"]):
                    t.use("hand", LAND)
            if enemy and turn == 1:
                _opposing_turn(t, 2)
                play_other(t, "Memnite")
                continue
            enough_land = sum(c["name"] == LAND for c in t.own["battlefield"]) >= len(cost) + (helper == "Wild Growth")
            if enough_land and (not grave or sum(c["name"] == helper for c in t.own["hand"]) >= 3):
                break
        if helper == "Wild Growth":
            pay(t, "G")
            _resolve(t, helper, t.use("hand", helper))
        if grave:
            for count in range(3):
                t.use("hand", helper)
                for _ in range(30):
                    if t.own["graveyard"].count(helper) == count + 1:
                        break
                    _advance(t)
                assert t.own["graveyard"].count(helper) == count + 1
        pay(t, cost)
        before = t.own["libraryCount"]
        t.use("hand", name)
        seen = False
        for _ in range(70):
            if any(item["kind"] == "spell" and item["source"]["printingKey"] == KEYS[name]
                   for item in t.view["stackItems"]):
                for view in t.frame["views"]:
                    spell, = [x for x in view["stackItems"] if x["kind"] == "spell"]
                    assert spell["source"]["printingKey"] == KEYS[name]
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                for view in t.frame["views"]:
                    own, opp = view["players"]
                    if grave:
                        assert any(c["printingKey"] == KEYS[name] for c in own["battlefield"])
                        assert len(own["exileCards"]) == 3
                        assert all(c["printingKey"] == KEYS[helper] for c in own["exileCards"])
                        continue
                    assert name in own["graveyard"]
                    if helper == "Wild Growth":
                        assert helper in own["graveyard"] and own["libraryCount"] == before - 1
                    elif enemy:
                        assert "Memnite" in opp["graveyard"]
                    else:
                        assert own["libraryCount"] == before - 2
                return
            if name == "Ad Nauseam" and t.request["kind"] == "dialog":
                t.choose("choice:0" if before - t.own["libraryCount"] < 2 else "choice:1")
            else:
                _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))


def check(name, spec):
    if name == "Inevitable Betrayal":
        return _suspend(name)
    if name in {"Ad Nauseam", "Break the Spell", "Induce Despair", "Skaab Ruinator"}:
        return _special(name)
    if name in {"Exile", "Deep Wood", "Yare"}:
        kind, foe, land, needed = 14237, "Runeclaw Bear", "Forest", 2
    elif name == "Bolt Bend":
        kind, foe, land, needed = 14283, "Shock", "Mountain", 1
    elif name in {"Complicate","Counterpoint","Spelljack","Insidious Will","Spectral Denial","Illumination"}:
        kind, foe, land, needed = 14218, "Runeclaw Bear", "Forest", 2
        if name == "Illumination":
            foe = "Prismatic Lens"
    else:
        return lunar_protocol.check(name, spec)
    assert kind in COMBAT | SHOCK | RESPONSE
    pool = {name: 12, "Memnite": 12, LAND: 36} if name == "Yare" else {name: 12, LAND: 48}
    with table(pool, 1, life=50, opponent={land: 36, foe: 24}) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        cost = mana_colors(card, 2)
        original = _defense(t) if name == "Yare" else _setup(t, kind, cost, foe, land, needed)
        pay(t, cost)
        t.use("hand", name)
        seen = False
        for _ in range(80):
            if any(x["source"]["printingKey"] == KEYS[name] for x in t.view["stackItems"]):
                for v in t.frame["views"]:
                    spell, = [x for x in v["stackItems"] if x["source"]["printingKey"] == KEYS[name]]
                    assert spell["kind"] == "spell"
                    if name != "Deep Wood":
                        assert spell["targets"][0]["id" if kind in COMBAT else "stackId"] == original
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                for v in t.frame["views"]:
                    if name == "Yare":
                        blocker, = [c for c in v["players"][0]["battlefield"] if c["id"] == original]
                        assert (blocker["power"], blocker["toughness"]) == (4, 1)
                    assert any(c["printingKey"]==KEYS[name] for c in v["players"][0]["graveyardCards"])
                return
            if "X =" in t.options.get("choice:2",""):
                t.choose("choice:2")
            else:
                _advance(t)
        raise AssertionError((name,t.options))
