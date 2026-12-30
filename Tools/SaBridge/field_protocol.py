"""Live two-seat fixtures with explicit prerequisites, targets and post-resolution zones."""
from delta_spell_protocol import LAND, KEYS, table, pay
from evasion_smoke import play_other
from static_smoke import main
from wave_protocol import _advance
from delta_static_protocol import colors

GRAVE = {"Aid the Fallen", "Back on Track", "Fungal Rebirth",
         "Necromantic Summons", "Okiba Salvage", "Urborg Repossession"}
FIGHT = {"Devouring Tendrils", "Thing Swing", "Throw from the Saddle", "Seatower Imprisonment", "Withdraw"}
LANDS = {"Genju of the Falls": "Island", "Genju of the Spires": "Mountain", "Blizzard": "Snow-Covered Forest",
         "Echoes of Eternity": "Wastes"}
SUPPORT = {
    "Animate Wall":"Wall of Hope", "Glyph of Life":"Wall of Hope", "Glyph of Destruction":"Wall of Hope",
    "Grip of Phyresis":"Bone Saw", "HULK SMASH!":"Bone Saw",
    "Isildur's Fateful Strike":"Isamaru, Hound of Konda", "Kamahl's Druidic Vow":"Isamaru, Hound of Konda",
    "Champion of the Clachan":"Universal Automaton", "Champion of the Path":"Universal Automaton",
    "Champions of the Shoal":"Universal Automaton", "Time Lord Regeneration":"Universal Automaton",
    "Infinite Diversity":"Shock", "Sorceress's Schemes":"Shock", "For the Common Good":"Raise the Alarm",
    "Wurmweaver Coil":"Runeclaw Bear", "Clawing Torment":"Runeclaw Bear", "Foul Presence":"Runeclaw Bear",
    "Aura Graft":"Memnite", "Dance of the Dead":"Walking Corpse",
}
ORDERED_ENTRY = {"Sigardian Evangel", "Celebrate the Mountain-king"}
VARIABLE = {"Chamber Sentry", "Haldir, Lórien Lieutenant", "Neverwinter Hydra", "Ugin's Conjurant"}
DIES = {"Activated Sleeper", "Brain Gorgers", "Harvest Wurm", "Knight of the Mists", "Wormfang Drake"}
CARDS = GRAVE | FIGHT | LANDS.keys() | SUPPORT.keys() | VARIABLE | DIES | ORDERED_ENTRY | {
    "Morningtide's Light", "Glorious End", "Glitch Interpreter", "Arid Archway", "Call the Crash"
}


def _until(t, pred):
    for _ in range(100):
        if pred():
            return
        _advance(t)
    raise AssertionError((t.view["turn"], t.request.get("kind"), t.options))


def _helper(t, name, colors):
    pay(t, colors)
    t.use("hand", name)
    if name == "Shock" and any(c["name"]=="Walking Corpse" for c in t.own["battlefield"]):
        t.use("battlefield","Walking Corpse")
    _until(t, lambda: not t.view["stackCount"] and t.request["kind"] == "InputPassPriority")


def _exercise(t, name, spec):
    key = KEYS[name]
    before = {c["id"] for c in t.own["hand"]}
    card = t.use("hand", name)
    assert card["printingKey"] == key
    seen = ordered = False
    for _ in range(100):
        if any(c["kind"] == "spell" and c["source"]["printingKey"] == key for c in t.view["stackItems"]):
            for v in t.frame["views"]:
                assert any(c["kind"] == "spell" and c["source"]["printingKey"] == key for c in v["stackItems"])
            seen = True
        elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
            zone = "graveyardCards" if name in DIES or spec["lane"] == "spell" else "battlefield"
            if name in {"Morningtide's Light", "Glorious End", "Infinite Diversity"}:
                zone = "exileCards"
            if name == "Glitch Interpreter":
                assert any(c["id"] != card["id"] and c["printingKey"] == key for c in t.own["hand"])
                assert any(c.get("faceDown") for c in t.own["battlefield"])
                return
            if name in ORDERED_ENTRY:
                assert ordered
                if name == "Sigardian Evangel":
                    assert any(c["id"] not in before and c["name"] == name for c in t.own["hand"])
                for v in t.frame["views"]:
                    if name == "Sigardian Evangel":
                        assert any(c["name"] == "Memnite" and c["tapped"] for c in v["players"][1]["battlefield"])
                    else:
                        assert any(c["name"] == "Memnite" for c in v["players"][1]["exileCards"])
                        soldier, = [c for c in v["players"][0]["battlefield"] if c.get("token")]
                        assert (soldier["power"], soldier["toughness"]) == (1, 1)
                        assert soldier["tokenSourcePrintingKey"] == key
            for v in t.frame["views"]:
                assert any(c["printingKey"] == key for c in v["players"][0][zone]), (name, zone, t.own["graveyard"], [c["name"] for c in t.own["battlefield"]])
            return
        if not seen and "X" in card["manaCost"] and t.options.get("choice:0") in {"0", "X = 0"} and "choice:1" in t.options:
            t.choose("choice:1")
            continue
        if "submit-order" in t.options:
            assert sum(key.startswith("order:") for key in t.options) >= 2
            ordered = True
        if name == "Celebrate the Mountain-king" and t.request["kind"] == "InputSelectTargets":
            target = next((o["id"] for o in t.request["options"] if not o.get("selected") and o["id"].startswith("card:")), None)
            if target:
                t.choose(target)
                continue
        _advance(t)
    raise AssertionError((name, seen, t.request.get("kind"), t.options))


def check(name, spec):
    land = LANDS.get(name, LAND)
    helper = SUPPORT.get(name, "Endless One" if name in GRAVE else "Memnite")
    support = {"Universal Automaton":"G", "Wall of Hope":"W", "Isamaru, Hound of Konda":"W",
               "Shock":"R", "Raise the Alarm":"GW", "Runeclaw Bear":"GG"}.get(helper, "")
    pool = {name:12, helper:12, land:36}
    if name == "Aura Graft":
        pool = {name:12, "Memnite":12, "Holy Strength":12, land:24}
        support = "W"
    elif name=="Dance of the Dead":
        pool = {name:12, "Walking Corpse":12,"Shock":12,land:24}
        support="GBR"
    opponent = {"Memnite":60} if name in FIGHT | ORDERED_ENTRY or name=="Glyph of Destruction" else None
    with table(pool, 1, life=60, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        if name == "Arid Archway":
            t.use("hand", LAND)
            main(t,3)
            t.use("hand",name)
            _until(t, lambda: t.request["kind"]=="InputSelectCardsFromList")
            t.use("battlefield", LAND)
            t.choose("confirm-cards")
            _until(t, lambda: not t.view["stackCount"] and t.request["kind"]=="InputPassPriority")
            for v in t.frame["views"]:
                assert any(c["printingKey"]==KEYS[name] for c in v["players"][0]["battlefield"])
            return
        cost = colors(card, 1)
        turns = len(cost) + len(support)
        for j in range(turns):
            main(t,2*j+1)
            t.use("hand",land)
            if j == 0 and opponent:
                t.forward(lambda: t.view["turn"]==2 and t.seat==2 and t.view["phase"]=="MAIN1")
                play_other(t,"Memnite")
        if name == "Dance of the Dead":
            _helper(t,"Walking Corpse","GB")
            _helper(t,"Shock","R")
        elif name == "Aura Graft":
            _helper(t,"Memnite","")
            _helper(t,"Holy Strength","W")
        elif name in GRAVE:
            _helper(t,helper,"")
            assert helper in t.own["graveyard"]
        elif name in SUPPORT or name in FIGHT or name in DIES:
            _helper(t,helper,support)
        if name=="Glyph of Destruction":
            t.forward(lambda: t.seat==2 and t.request["kind"]=="InputAttack")
            t.choose("attack-all")
            t.choose("ok")
            t.forward(lambda:t.seat==1 and t.request["kind"]=="InputBlock")
            t.choose(next(k for k in t.options if k.startswith("block:")))
            t.choose("ok")
            t.forward(lambda:t.seat==1 and t.request["kind"]=="InputPassPriority")
        if land == LAND:
            pay(t,cost)
        _exercise(t,name,spec)
