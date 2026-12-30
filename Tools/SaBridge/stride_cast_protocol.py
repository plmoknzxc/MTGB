"""Two-seat coverage of casts using native hand, mode, payment and target actions."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from static_smoke import main
import stride_profiles
from wave_protocol import _advance, _mana

_LAND = "Mana Confluence"
_ALLY = {4, 9, 19, 21, 22, 36, 43, 47, 50, 57, 60, 66, 67, 70, 71, 72, 79, 86, 89, 103, 105, 106}
_GRAVE = {17, 52, 92, 93}
_ENEMY = {1, 4, 9, 10, 11, 13, 14, 15, 19, 20, 27, 31, 32, 35, 44, 47, 48, 53, 56, 57, 62, 63,
          64, 69, 70, 73, 74, 76, 82, 88, 89, 90, 95, 101, 104}
_RED = {8, 18, 46}


def check(name, spec):
    from pipeline_smoke import pay
    row = stride_profiles.cases()[name]
    assert (spec["lane"], spec["fixture"]) == ("cast", row["seq"])
    s = row["case"]
    helper = "Street Wraith" if s in _GRAVE else "Memnite"
    pool = {name: 10, helper: 6, _LAND: 44}
    opponent = {"Mountain": 40, "Fervor": 20} if s in _RED else {"Ornithopter": 60}
    with table(pool, 1, life=40, opponent=opponent) as t:
        source = next(c for c in t.own["hand"] if c["name"] == name)
        assert source["printingKey"] == KEYS[name]
        if s in _GRAVE | _ALLY:
            t.use("hand", helper)
            for _ in range(20):
                if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                    break
                _advance(t)
            assert helper in t.own["graveyard"] or any(c["name"] == helper for c in t.own["battlefield"])
        colors = _mana(source)
        if s == 11:
            colors.append("G")
        rounds = max(len(colors), 3 if s in _RED else 0)
        for index in range(rounds):
            main(t, 1 + index * 2)
            t.use("hand", _LAND)
            if s in _RED and index < 3:
                t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 + index * 2 and t.view["phase"] == "MAIN1")
                play_other(t, "Mountain")
                if index == 2:
                    play_other(t, "Fervor")
        if s in _ENEMY | _RED:
            turn = 2 * rounds
            if s in _ENEMY:
                t.forward(lambda: t.seat == 2 and t.view["turn"] == turn and t.view["phase"] == "MAIN1")
                play_other(t, "Ornithopter")
            main(t, turn + 1)
        pay(t, colors)
        played = t.use("hand", name)
        assert played["id"] == source["id"]
        seen = False
        for _ in range(70):
            if any(item["kind"] == "spell" and item["source"]["name"] == name for item in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(item["kind"] == "spell" and item["source"]["printingKey"] == KEYS[name]
                               for item in view["stackItems"])
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                if row["damage"]:
                    assert any(c["printingKey"] == KEYS[name] for c in t.own["battlefield"])
                else:
                    assert name in t.own["graveyard"]
                return
            _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))

