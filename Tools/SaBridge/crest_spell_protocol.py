"""Play from a real opening hand. Check both seats' stack identity and final zone."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from wave_protocol import _advance, _mana

_ALLY = {"Ancestral Anger", "Arrester's Zeal", "Dynacharge", "Elvish Fury",
         "Fevered Strength", "Geistwave", "Haze of Rage", "Lethal Sting",
         "Might of Old Krosa", "Simulacrum", "Strength of Arms", "Tinker",
         "Unlicensed Disintegration", "Bond of Discipline"}
_EXILED = {"Into the Time Vortex", "Surreal Memoir", "Temporal Mastery",
           "Temporal Trespass", "Time Stop"}


def main(t, turn):
    # Decline incidental miracle offers on the way to a full-price hand cast.
    for _ in range(80):
        if (t.seat == 1 and t.view["turn"] == turn and t.view["phase"] == "MAIN1"
                and t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]):
            return
        if t.options.get("choice:1") == "否":
            t.choose("choice:1")
        elif "no" in t.options:
            t.choose("no")
        else:
            _advance(t)
    raise AssertionError((turn, t.options))


def _awaken(name):
    with table({name: 12, "Island": 48}, 1, life=40, opponent={"Ornithopter": 60}) as t:
        for turn in range(1, 10, 2):
            main(t, turn)
            t.use("hand", "Island")
        t.forward(lambda: t.seat == 2 and t.view["turn"] == 10 and t.view["phase"] == "MAIN1")
        play_other(t, "Ornithopter")
        main(t, 11)
        target = t.opp["battlefield"][0]["id"]
        land = t.own["battlefield"][-1]["id"]
        t.use("hand", name)
        t.choose(next(k for k, label in t.options.items() if "醒转" in label))
        t.choose(f"card:{target}")
        assert "醒转" in t.request["message"]
        t.choose(f"card:{land}")
        for view in t.frame["views"]:
            assert view["stackItems"][-1]["source"]["printingKey"] == KEYS[name]
        main(t, 11)
        assert not t.opp["battlefield"]
        for view in t.frame["views"]:
            body = next(c for c in view["players"][0]["battlefield"] if c["id"] == land)
            assert (str(body["power"]), str(body["toughness"])) == ("3", "3")


def check(name, spec):
    import crest_profiles
    from pipeline_smoke import pay
    row = crest_profiles.cases()[name]
    assert (spec["fixture"], spec["lane"]) == (row["seq"], "spell")
    if name == "Clutch of Currents":
        _awaken(name)
    land = "Mana Confluence"
    pool = {name: 10, "Memnite": 6, land: 44} if name in _ALLY else {name: 12, land: 48}
    opponent = "Island" if name == "Star of Extinction" else "Ornithopter"
    if name == "Appetite for Brains":
        opponent = "Rumbling Baloth"
    with table(pool, 1, life=40, opponent={opponent: 60}) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        if name in _ALLY:
            t.use("hand", "Memnite")
            main(t, 1)
        x = 0 if name in {"Skeletal Scrying", "Detonate", "Stolen by the Fae"} else 2
        colors = _mana({**card, "manaCost": card["manaCost"].replace("{X}", f"{{{x}}}")})
        for i in range(len(colors)):
            main(t, 2*i + 1)
            t.use("hand", land)
        turn = 2*len(colors)
        t.forward(lambda: t.seat == 2 and t.view["turn"] == turn and t.view["phase"] == "MAIN1")
        if name != "Appetite for Brains":
            play_other(t, opponent)
        main(t, turn + 1)
        pay(t, colors)
        assert t.use("hand", name)["id"] == card["id"]
        seen = looked = False
        for _ in range(96):
            if t.request["kind"] == "RevealCards" and name in {"Peek", "Gitaxian Probe", "Castigate", "Appetite for Brains"}:
                assert not looked and t.seat == 1
                expected = t.frame["views"][1]["players"][1]["hand"]
                assert expected and [c["id"] for c in t.request["previewCards"]] == [
                    c["id"] for c in expected]
                assert all(c["name"] == opponent and c["zone"] == "Hand"
                           for c in t.request["previewCards"])
                assert set(t.options) == {"confirm-cards"}
                looked = True
            if any(s["source"]["name"] == name and s["kind"] == "spell" for s in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(s["kind"] == "spell" and s["source"]["printingKey"] == KEYS[name]
                               for s in view["stackItems"])
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                if name in {"Peek", "Gitaxian Probe", "Castigate", "Appetite for Brains"}:
                    assert looked, name
                if name in _EXILED:
                    assert name not in t.own["graveyard"]
                else:
                    assert name in t.own["graveyard"]
                return
            if not seen and "{X}" in card["manaCost"] and str(x) in t.options.values():
                t.choose(next(k for k, v in t.options.items() if v == str(x)))
            else:
                _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))
