"""Live casts with targets, graveyard costs, and long mana curves."""
from delta_static_protocol import colors
from evasion_smoke import play_other
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main, permanent
from wave_protocol import _advance, _resolve

ELF = "Llanowar Elves"
MANA = "Mana Confluence"
DEAD = {"A-Cobbled Lancer", "A-Graveyard Shift", "A-Return Upon the Tide"}
MULTI = {"A-Bretagard Stronghold", "A-Dueling Coach"}
NAMES = DEAD | MULTI | {"A-Divide by Zero", "A-Earthquake Dragon", "A-Incriminate", "A-Knockout Blow"}


def check(name, row, spec):
    key = KEYS[name]
    if (name not in NAMES or name != row["name"] or key not in row["printings"]
            or (row["seq"], row["lane"]) != (spec["fixture"], spec["lane"])):
        raise ValueError("Mismatched target fixture " + name)
    if name in MULTI:
        return _counters(name)
    opponent = None
    pool = {name: 12, ELF: 12, MANA: 36}
    if name == "A-Earthquake Dragon":
        pool = {name: 6, "Forest": 54}
    elif name == "A-Incriminate":
        pool = {name: 12, MANA: 48}
        opponent = {"Memnite": 60}
    elif name in DEAD:
        pool = {name: 12, ELF: 12, "Shock": 12, MANA: 24}

    with table(pool, 1, life=60, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == key
        cost = colors(card)
        if name == "A-Earthquake Dragon":
            for j in range(len(cost)):
                main(t, 2*j+1)
                t.use("hand", "Forest")
        elif name == "A-Incriminate":
            t.use("hand", MANA)
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
            for count in (1, 2):
                play_other(t, "Memnite")
                t.forward(lambda: t.seat == 2 and len(t.opp["battlefield"]) == count and not t.view["stackCount"])
            main(t, 3)
            pay(t, cost)
        else:
            t.use("hand", MANA)
            pay(t, "G")
            _resolve(t, ELF, t.use("hand", ELF))
            main(t, 3)
            t.use("hand", MANA)
            if name in DEAD:
                pay(t, "R")
                bolt = t.use("hand", "Shock")
                t.choose("card:" + str(permanent(t.own, ELF)["id"]))
                _resolve(t, "Shock", bolt)
                assert ELF in t.own["graveyard"]
            for j in range(2, len(cost)):
                main(t, 2*j+1)
                t.use("hand", MANA)
            if name == "A-Knockout Blow":
                t.use("battlefield", ELF)
                assert permanent(t.own, ELF)["tapped"]
            pay(t, cost)

        life = t.own["life"]
        t.use("hand", name)
        seen = False
        for _ in range(48):
            if any(s["kind"] == "spell" and s["source"]["name"] == name for s in t.view["stackItems"]):
                for view in t.frame["views"]:
                    spell, = [s["source"] for s in view["stackItems"] if s["kind"] == "spell"]
                    assert (spell["name"], spell["printingKey"]) == (name, key)
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                zone = "battlefield" if spec["creature"] else "graveyardCards"
                for view in t.frame["views"]:
                    card, = [c for c in view["players"][0][zone] if c["printingKey"] == key]
                    assert card["name"] == name
                    own, opp = view["players"]
                    if name == "A-Incriminate":
                        assert len(opp["battlefield"]) == 1 and opp["graveyard"].count("Memnite") == 1
                    elif name == "A-Graveyard Shift":
                        assert permanent(own, ELF)["power"] == 2 and ELF not in own["graveyard"]
                    elif name == "A-Return Upon the Tide":
                        assert permanent(own, ELF)["power"] == 1
                        assert sum(c["name"] == "Elf Warrior Token" for c in own["battlefield"]) == 3
                    elif name == "A-Cobbled Lancer":
                        assert ELF not in own["graveyard"] and any(c["name"] == ELF for c in own["exileCards"])
                    elif name == "A-Knockout Blow":
                        assert ELF in own["graveyard"] and own["life"] == life + 2
                    elif name == "A-Earthquake Dragon":
                        assert (card["power"], card["toughness"]) == (10, 10)
                    elif name == "A-Divide by Zero":
                        assert all(c["name"] != ELF for c in own["battlefield"])
                        assert any(c["name"] == ELF for c in t.own["hand"])
                return
            _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))

def _counters(name):
    stronghold = name == "A-Bretagard Stronghold"
    with table({name: 12, "Memnite": 16, MANA: 32}, 1, life=60) as t:
        for j in range(4):
            main(t, 2*j+1)
            t.use("hand", name if stronghold and not j else MANA)
            if stronghold and not j:
                for view in t.frame["views"]:
                    land = permanent(view["players"][0], name)
                    assert land["printingKey"] == KEYS[name] and land["tapped"]
        for _ in range(2):
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
        targets = ["card:" + str(c["id"]) for c in t.own["battlefield"] if c["name"] == "Memnite"]
        assert len(targets) == 2
        pay(t, "GWW" if stronghold else "GGGW")
        t.use("battlefield" if stronghold else "hand", name)
        if stronghold:
            assert t.request["message"] == "getAbilityToPlay" and "{G}" in t.options["choice:0"]
            t.choose("choice:1")

        seen = set()
        for _ in range(28):
            if t.request["kind"] == "InputSelectTargets":
                assert (t.request["minCount"], t.request["maxCount"]) == (1, 2), t.request
                count = t.request["selectedCount"]
                assert ("ok" in t.options) == (count > 0)
                t.choose(targets[count] if count < 2 else "ok")
                continue
            if t.view["stackCount"]:
                for view in t.frame["views"]:
                    item, = view["stackItems"]
                    assert item["source"]["name"] == name and item["source"]["printingKey"] == KEYS[name]
                seen.add(item["kind"])
            elif t.request["kind"] == "InputPassPriority":
                break
            _advance(t)
        assert seen == ({"ability"} if stronghold else {"spell", "trigger"})
        for view in t.frame["views"]:
            player = view["players"][0]
            pair = [c for c in player["battlefield"] if c["name"] == "Memnite"]
            assert [c["power"] for c in pair] == [2, 2]
            if stronghold:
                assert name in player["graveyard"]
                assert all({"VIGILANCE", "LIFELINK"} <= set(c["keywords"]) for c in pair)
            else:
                assert permanent(player, name)["printingKey"] == KEYS[name]
        if not stronghold:
            main(t, 9)
            pay(t, "W")
            t.use("battlefield", name)
            for view in t.frame["views"]:
                item, = view["stackItems"]
                assert item["kind"] == "ability" and item["source"]["printingKey"] == KEYS[name]
            t.forward(lambda: t.request["kind"] == "InputPassPriority" and not t.view["stackCount"])
            for view in t.frame["views"]:
                field = view["players"][0]["battlefield"]
                assert [c["power"] for c in field if c["name"] == "Memnite"] == [3, 3]
                assert permanent(view["players"][0], name)["tapped"]
