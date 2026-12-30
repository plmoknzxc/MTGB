"""Replay the move spells in a real two-seat game, including their setup costs."""
import re

from evasion_smoke import play_other
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _advance

_COUNTERS = {
    "Absorb", "Dissolve", "Sinister Sabotage", "Thought Collapse", "Undermine", "Ionize",
    "Countermand", "Deny the Witch", "Didn't Say Please", "Fall of the Gavel", "Memory Drain",
    "Ooze Spill", "Psychic Strike",
}
_FIELD = {
    "Unexpectedly Absent", "Deglamer", "Unravel the Aether", "Rebuking Ceremony", "Recoil",
    "Gone Missing", "Unauthorized Exit", "Banishing Betrayal", "Proctor's Gaze",
    "Sea God's Revenge", "Unexplained Disappearance",
}
_GRAVE = {
    "Exhume", "Noxious Revival", "Reinforcements", "Beacon of Unrest", "Macabre Waltz",
    "Pulse of Murasa", "Recover", "Urborg Uprising", "Late to Dinner", "Restock",
    "Treasured Find", "Bond of Revival", "Revive the Shire", "Mourner's Surprise",
    "Pull from the Grave", "Serene Remembrance",
}
_MEMNITE = {
    "Tendrils of Despair", "Fanatical Offering", "Harvest Season", "Keep Watch",
    "Traverse the Outlands", "Celebrate the Harvest", "Monumental Corruption",
    "Machinate", "Perilous Research",
}
_HELPERS = {
    "Pull from Eternity": "Simian Spirit Guide",
    "Flood of Recollection": "Gut Shot",
    "Loyal Tutor": "Jace, Memory Adept",
}
_LAND = "Mana Confluence"


def _setup(t, name, turns):
    if name in _GRAVE:
        for index in range(2 if name == "Restock" else 1):
            t.use("hand", "Street Wraith")
            for _ in range(14):
                if t.own["graveyard"].count("Street Wraith") > index and not t.view["stackCount"]:
                    break
                _advance(t)
            else:
                raise AssertionError("Street Wraith did not cycle")
    if name in _MEMNITE:
        t.use("hand", "Memnite")
        t.forward(lambda: not t.view["stackCount"])
    if name == "Pull from Eternity":
        t.use("hand", "Simian Spirit Guide")
        for _ in range(8):
            if any(c["name"] == "Simian Spirit Guide" for c in t.own["exileCards"]):
                break
            _advance(t)
        else:
            raise AssertionError("Simian Spirit Guide did not go to exile")
    if name == "Flood of Recollection":
        t.use("hand", "Gut Shot")
        for _ in range(20):
            if "Gut Shot" in t.own["graveyard"]:
                break
            _advance(t)
        else:
            raise AssertionError("Gut Shot did not resolve")

    # Let seat two discard to hand size before targeting its graveyard.
    start = 3 if name in ("Cremate", "Vile Rebirth", "Shadowfeed") else 1
    for i in range(turns):
        main(t, start + 2*i)
        t.use("hand", _LAND)
        if name == "Plow Under" and i < 2:
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2*i+2 and t.view["phase"] == "MAIN1")
            play_other(t, "Island")
    if name in _COUNTERS | _FIELD:
        t.forward(lambda: t.seat == 2 and t.view["turn"] == 2*turns and t.view["phase"] == "MAIN1")
        for _ in range(2 if name == "Rebuking Ceremony" else 1):
            play_other(t, "Memnite")
            if name in _COUNTERS:
                t.forward(lambda: t.seat == 1 and t.view["stackCount"] == 1)
            else:
                t.forward(lambda: t.seat == 2 and not t.view["stackCount"])
        if name in _FIELD:
            main(t, 1 + 2*turns)
    if name in ("Keep Watch", "Harvest Season"):
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputPassPriority" and
                  (name == "Keep Watch" or t.view["phase"] == "MAIN2"))


def _play(t, name, colors):
    from pipeline_smoke import pay

    _setup(t, name, len(colors))
    pay(t, colors)
    before = t.own["libraryCount"]
    card = t.use("hand", name)
    assert card["printingKey"] == KEYS[name]
    seen = False
    for _ in range(100):
        if any(item["source"]["name"] == name for item in t.view["stackItems"]):
            seen = True
            for view in t.frame["views"]:
                assert any(item["source"]["printingKey"] == card["printingKey"]
                           for item in view["stackItems"])
        elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
            if name == "How to Keep an Izzet Mage Busy":
                assert any(c["printingKey"] == card["printingKey"] and c["id"] != card["id"]
                           for c in t.own["hand"])
            elif name in ("Restock", "Treasured Find", "Flood of Recollection"):
                assert any(c["name"] == name for c in t.own["exileCards"])
            elif name in ("Serene Remembrance", "Beacon of Unrest", "Blue Sun's Zenith"):
                assert name not in t.own["graveyard"]
                assert t.own["libraryCount"] >= before + 1 - int(name == "Blue Sun's Zenith")
            else:
                assert name in t.own["graveyard"], (name, t.own["graveyard"])
            if name in _COUNTERS:
                assert "Memnite" in t.opp["graveyard"] and not t.opp["battlefield"]
            return
        if not seen and "X" in card["manaCost"] and "1" in t.options.values():
            t.choose(next(k for k, v in t.options.items() if v == "1"))
        else:
            _advance(t)
    raise AssertionError((name, t.request["kind"], t.options))


def check(name, spec):
    assert spec["lane"] == "move"
    helper = "Street Wraith" if name in _GRAVE else _HELPERS.get(name)
    if name in _MEMNITE or name in ("Enlightened Tutor", "Worldly Tutor", "Sylvan Tutor",
                                    "Buried Alive", "Congregation at Dawn"):
        helper = "Memnite"
    pool = {name: 12, _LAND: 48} if not helper else {name: 12, helper: 12, _LAND: 36}
    if name == "Restock":
        # Seed 819 puts two cycling cards in the opening hand in this deck order.
        pool = {"Street Wraith": 21, name: 10, _LAND: 29}
    opponent = {"Island": 60} if name == "Plow Under" else {"Memnite": 60}
    with table(pool, 1, life=40, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        colors = []
        for symbol in re.findall(r"\{([^{}]+)\}", card["manaCost"]):
            if symbol.isdigit():
                colors.extend(["G"] * int(symbol))
            elif symbol == "X":
                colors.append("G")
            else:
                colors.append(next(c for c in symbol if c in "WUBRG"))
        _play(t, name, colors)

