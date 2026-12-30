"""Two real seats cast normally or mutate in either order with the same host."""
import re

from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main, permanent
from wave_protocol import _advance, _resolve

HOST = "Memnite"
MANA = "Mana Confluence"


def _play(name, row, spec, over):
    with table({name: 12, HOST: 12, MANA: 36}, 1, life=60) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        price = re.search(r"合变\s*((?:\{[^{}]+\})+)", spec["trigger"])[1]
        cost = price if over is not None else card["manaCost"]
        colors = []
        for pip in re.findall(r"\{([^{}]+)\}", cost):
            if pip.isdigit():
                colors.extend(["G"] * int(pip))
            else:
                colors.append(pip[-1] if over is False else pip[0])
        for j in range(len(colors)):
            main(t, 2*j + 1)
            t.use("hand", MANA)
        _resolve(t, HOST, t.use("hand", HOST))
        host = permanent(t.own, HOST)
        target = "card:" + str(host["id"])
        pay(t, colors)
        t.use("hand", name)
        assert t.request["kind"] == "dialog" and t.request["message"] == "getAbilityToPlay", t.options
        assert t.request["sourceCard"]["id"] == card["id"] == t.request["sourceCardId"]
        modes = {o["id"]: o.get("faceKind") for o in t.request["options"]}
        if over is None:
            assert modes["choice:0"] == "normal"
            if name == "Archipelagore":
                assert modes["choice:1"] == "alternative"
            assert card["manaCost"] in t.options["choice:0"]
            t.choose("choice:0")
            _resolve(t, name, card)
            for view in t.frame["views"]:
                player = view["players"][0]
                assert permanent(player, HOST)["id"] == host["id"]
                unit = permanent(player, name)
                assert unit["id"] != host["id"] and unit["printingKey"] == KEYS[name]
            return
        assert modes["choice:1"] == "alternative"
        assert price in t.options["choice:1"], t.options
        if over:
            t.choose("choice:1")
            t.choose("cancel")
            assert not t.view["stackCount"] and card in t.own["hand"]
            t.use("hand", name)
        t.choose("choice:1")
        assert t.request["kind"] == "InputSelectTargets", t.options
        assert t.request["sourceCard"]["id"] == card["id"] == t.request["sourceCardId"]
        assert t.request["abilityKind"] == "spell" and price in t.request["abilityText"]
        assert t.request["minCount"] == t.request["maxCount"] == 1
        assert set(t.options) == {target, "cancel"}, t.options
        t.choose("card:" + str(card["id"]), reject=True)
        t.choose(target)
        for view in t.frame["views"]:
            spell, = view["stackItems"]
            assert spell["kind"] == "spell" and spell["source"]["printingKey"] == KEYS[name]
        merged = False
        for _ in range(64):
            if t.options.get("choice:0") == "置于上方":
                assert not merged and t.seat == t.first and t.request["kind"] == "dialog"
                assert t.options["choice:1"] == "置于下方"
                merged = True
                t.choose("choice:0" if over else "choice:1")
            elif t.options.get("choice:0") == "放进战场" and name == "Illuna, Apex of Wishes":
                assert merged and t.options["choice:1"] == "置于手上"
                t.choose("choice:0" if over else "choice:1")
            elif t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]:
                assert merged, (name, t.options)
                break
            else:
                _advance(t)
        else:
            raise AssertionError((name, t.request["kind"], t.options))
        for view in t.frame["views"]:
            field = view["players"][0]["battlefield"]
            unit, = [c for c in field if c["id"] == host["id"]]
            top = name if over else HOST
            assert (unit["name"], unit["printingKey"]) == (top, KEYS[top])
            rules = unit["currentRules"]
            assert "上层「" in rules and "下层「" in rules, rules
            assert ("上层「" if over else "下层「") + row["zh"] + "」" in rules, rules
            assert price in rules, rules


def _nethroi(name):
    # Two real cleanup discards, then mutate underneath a third Memnite.
    with table({name: 10, HOST: 20, MANA: 30}, 1, life=60) as t:
        for turn in (3, 5):
            main(t, turn)
            card = next(c for c in t.own["hand"] if c["name"] == HOST)
            target = "card:" + str(card["id"])
            t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList"
                      and target in t.options)
            t.choose(target)
            if "confirm-cards" in t.options:
                t.choose("confirm-cards")
        for turn in range(7, 21, 2):
            main(t, turn)
            t.use("hand", MANA)
        _resolve(t, HOST, t.use("hand", HOST))
        host = permanent(t.own, HOST)
        pay(t, "GGGGGBB")
        t.use("hand", name)
        t.choose("choice:1")
        t.choose("card:" + str(host["id"]))
        t.forward(lambda: t.options.get("choice:1") == "置于下方")
        t.choose("choice:1")
        targets = ["card:" + str(c["id"]) for c in t.own["graveyardCards"] if c["name"] == HOST]
        assert len(targets) == 2
        for i, target in enumerate(targets):
            assert t.request["kind"] == "InputSelectTargets"
            assert (t.request["minCount"], t.request["maxCount"]) == (0, 2)
            assert t.request["selectedCount"] == i
            t.choose(target)
        assert t.request["selectedCount"] == 2
        t.choose("ok")
        t.forward(lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")
        for view in t.frame["views"]:
            player = view["players"][0]
            assert not player["graveyardCards"]
            assert sum(c["name"] == HOST for c in player["battlefield"]) == 3


def check(name, row, spec):
    assert (row["name"], row["seq"]) == (name, spec["fixture"])
    for over in (None, True, False):
        _play(name, row, spec, over)
    if name == "Nethroi, Apex of Death":
        _nethroi(name)
