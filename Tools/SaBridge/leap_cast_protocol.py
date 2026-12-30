"""Two-seat spell casting including target, cost, search and resolution options."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance, _mana

_ALTERNATE = {
    "Vandalblast": (5, "Mountain", "超载"),
    "Damn": (4, "Plains", "超载"),
    "Rift Bolt": (1, "Mountain", "延缓"),
    "Burst Lightning": (5, "Mountain", "增幅"),
    "Chainer's Edict": (7, "Swamp", "返照"),
    "Throes of Chaos": (4, "Mountain", "追溯"),
    "Fiery Temper": (5, "Mana Confluence", "疯魔"),
    "Alchemist's Greeting": (5, "Mana Confluence", "疯魔"),
}


def _alternate(name):
    lands, land, mode = _ALTERNATE[name]
    pool = ({name: 12, "Pulsating Illusion": 12, land: 36} if mode == "疯魔"
            else {name: 12, land: 48})
    with table(pool, 1, life=40, opponent={"Ornithopter": 60}) as t:
        for ix in range(lands):
            main(t, ix * 2 + 1)
            t.use("hand", land)
            if ix == 0 and mode in {"超载", "返照"}:
                t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
                play_other(t, "Ornithopter")
            if ix == 1 and mode == "返照":
                t.use("hand", name)
                t.choose("player:2")
            if ix == lands - 1 and mode == "追溯":
                t.use("hand", name)
            if ix == lands - 1 and mode == "疯魔":
                t.use("hand", "Pulsating Illusion")
        if mode in {"超载", "返照", "疯魔"}:
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 * lands and t.view["phase"] == "MAIN1")
            play_other(t, "Ornithopter")
        main(t, 2 * lands + 1)
        before = len(t.opp["battlefield"])
        if mode == "疯魔":
            t.use("battlefield", "Pulsating Illusion")
            t.use("hand", name)
            t.choose("ok")
        elif mode in {"追溯", "返照"}:
            t.use("graveyardCards", name)
            assert mode in t.request["message"]
            if mode == "追溯":
                t.use("hand", land)
                t.choose("ok")
        else:
            t.use("hand", name)
            t.choose(next(k for k, text in t.options.items() if mode in text))
        seen = False
        for _ in range(60):
            if any(s["kind"] == "spell" and s["source"]["name"] == name for s in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(s["kind"] == "spell" and s["source"]["printingKey"] == KEYS[name]
                               for s in view["stackItems"])
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                break
            if t.request["kind"] == "InputConfirm" and mode in {"延缓", "疯魔"}:
                assert mode in t.request["message"]
                t.choose("yes")
            elif t.request["kind"] == "InputSelectTargets":
                if name == "Alchemist's Greeting":
                    t.choose("card:" + str(t.opp["battlefield"][0]["id"]))
                else:
                    t.choose("player:2")
            else:
                _advance(t)
        else:
            raise AssertionError((name, t.request["kind"], t.options))
        if mode == "超载":
            assert before == 2 and not t.opp["battlefield"]
        elif mode == "返照":
            assert name not in t.own["graveyard"] and before == 1 and not t.opp["battlefield"]
        elif mode == "追溯":
            assert land in t.own["graveyard"] and name in t.own["graveyard"]
        elif name == "Alchemist's Greeting":
            assert before == 1 and not t.opp["battlefield"]
        else:
            assert t.opp["life"] == (36 if mode == "增幅" else 37)



def check(name, spec):
    from pipeline_smoke import pay
    if name in _ALTERNATE:
        _alternate(name)
    land = "Mana Confluence"
    ally = name in {"Diabolic Intent", "Fists of Flame", "Triumph of the Hordes",
                    "Rootborn Defenses", "Akroma's Vengeance", "Gaze of Granite"}
    enemy = name in {"Tragic Slip", "Vandalblast", "Assassin's Trophy", "Dispatch",
                     "Chainer's Edict", "Fractured Identity", "Abrupt Decay", "Damn",
                     "Repeal", "In Garruk's Wake", "Insurrection", "Alchemist's Greeting"}
    pool = {name: 10, "Memnite": 6, land: 44} if ally else {name: 12, land: 48}
    with table(pool, 1, life=40, opponent={"Ornithopter": 60}) as t:
        source = next(c for c in t.own["hand"] if c["name"] == name)
        assert source["printingKey"] == KEYS[name]
        if ally:
            t.use("hand", "Memnite")
            main(t, 1)
        x = 0 if name == "Repeal" else 2
        colors = _mana({**source, "manaCost": source["manaCost"].replace("{X}", f"{{{x}}}")})
        for i in range(len(colors)):
            main(t, 1 + 2 * i)
            t.use("hand", land)
        if enemy:
            turn = len(colors) * 2
            t.forward(lambda: t.seat == 2 and t.view["turn"] == turn and t.view["phase"] == "MAIN1")
            play_other(t, "Ornithopter")
            main(t, turn + 1)
        pay(t, colors)
        played = t.use("hand", name)
        assert played["id"] == source["id"]
        seen = False
        for _ in range(70):
            if any(s["source"]["name"] == name and s["kind"] == "spell" for s in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(s["kind"] == "spell" and s["source"]["printingKey"] == KEYS[name]
                               for s in view["stackItems"])
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                assert name in t.own["graveyard"]
                return
            if "{X}" in source["manaCost"] and not seen and str(x) in t.options.values():
                t.choose(next(k for k, v in t.options.items() if v == str(x)))
            else:
                _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))

