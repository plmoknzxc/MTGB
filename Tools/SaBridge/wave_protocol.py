"""Two-seat admission checks for the pinned wave fixtures."""
import re

from land_smoke import KEYS, table
from static_smoke import main
import wave_profiles


_X = {"The Meathook Massacre": 2, "Pterafractyl": 1, "Ajani's Anguish": 1}
_COUNTERS = {"Voidslime", "It'll Quench Ya!"}
_RESPONSES = _COUNTERS | {"Pounce"}


def _mana(card):
    colors = []
    for symbol in re.findall(r"\{([^{}]+)\}", card["manaCost"]):
        if symbol.isdigit():
            colors.extend(["G"] * int(symbol))
        elif symbol == "X":
            colors.extend(["G"] * _X[card["name"]])
        else:
            colors.append(next(c for c in symbol if c in "WUBRGCS"))
    return colors


def _advance(t):
    opts = t.options
    if "submit-order" in opts:
        # The individual order rows are draggable labels, not response IDs.
        from delve_smoke import submit
        order = [int(key.split(":", 1)[1]) for key in opts if key.startswith("order:")]
        assert order and len(set(order)) == len(order), opts
        submit(t, list(reversed(order)))
        return
    for key in ("ok", "confirm-cards", "yes", "choice:0", "player:2"):
        if key in opts:
            t.choose(key)
            return
    for opt in t.request["options"]:
        key = opt["id"]
        if not opt.get("selected") and key not in ("undo-mana", "cancel", "back"):
            t.choose(key)
            return
    raise AssertionError((t.request["kind"], opts))


def _resolve(t, name, card, before=None):
    seen = False
    for _ in range(52):
        if t.view["stackCount"]:
            for view in t.frame["views"]:
                matches = [s for s in view["stackItems"] if s["source"]["name"] == name]
                if matches:
                    assert all(s["source"]["printingKey"] == card["printingKey"] for s in matches)
            if any(i["source"]["name"] == name for i in t.view["stackItems"]):
                assert all(any(i["source"]["name"] == name for i in view["stackItems"])
                           for view in t.frame["views"])
                seen = True
        elif t.request["kind"] == "InputPassPriority":
            assert seen or card["land"], (name, t.options)
            if name in ("Stonecloaker", "Storm Sculptor", "Keymaster Rogue"):
                assert t.own["handCount"] == before[0]
                assert any(c["printingKey"] == card["printingKey"] and c["id"] != card["id"]
                           for c in t.own["hand"])
                return
            if name == "Shivan Wumpus":
                assert t.own["libraryCount"] == before[1] + 1 and "Mana Confluence" in t.own["graveyard"]
                return
            if card["currentType"].split()[0] in ("Instant", "Sorcery") or name in (
                "Lord of Tresserhorn", "Caldera Hellion", "Munitions Expert",
                "Longhorn Firebeast", "Mold Demon", "Lurking Automaton",
            ):
                assert name in t.own["graveyard"], (name, t.own["graveyard"])
            else:
                assert any(c["printingKey"] == card["printingKey"] for c in t.own["battlefield"]), name
            return
        _advance(t)
    raise AssertionError((name, t.request["kind"], t.options))


def check_wave(name, spec):
    case = wave_profiles.cases()[name]
    assert (spec["fixture"], spec["lane"]) == (case["seq"], case["lane"])
    land = "Snow-Covered Island" if name == "Arcum's Astrolabe" else "Mana Confluence"
    support = {"Dismember", "Inside Out", "Sejiri Steppe",
               "Smoldering Spires", "Pounce", "The Meathook Massacre"}
    pool = {name: 12, land: 48}
    # Seed 819 places the first and second piles in the opening grip.
    if name == "Thought-Knot Seer":
        pool = {name: 12, "Wastes": 12, land: 36}
    elif name == "Ancestral Vengeance":
        pool = {name: 12, "Ornithopter": 12, land: 36}
    elif name in support:
        pool = {name: 12, "Memnite": 12, land: 36}
    opponent = {"Memnite": 60} if name in _RESPONSES else None
    with table(pool, 1, life=40, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        if "Aura" in card["currentType"] and len(pool) == 2:
            pool = {name: 12, "Memnite": 12, land: 36}
        else:
            return _play(t, name, card, pool, land)
    with table(pool, 1, life=40) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        _play(t, name, card, pool, land)


def _play(t, name, card, pool, land):
    from pipeline_smoke import pay
    for helper in ("Memnite", "Ornithopter"):
        if helper in pool:
            _resolve(t, helper, t.use("hand", helper))
    colors = _mana(card)
    if card["land"]:
        for i in range(2):
            main(t, 1+2*i)
            t.use("hand", land)
        main(t, 5)
    else:
        for i, c in enumerate(colors):
            main(t, 1+2*i)
            t.use("hand", "Wastes" if c == "C" else land)
        if name in _RESPONSES:
            from evasion_smoke import play_other
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 * len(colors) and t.view["phase"] == "MAIN1")
            play_other(t, "Memnite")
            if name == "Pounce":
                t.forward(lambda: t.seat == 1 and not t.view["stackCount"])
                assert any(c["name"] == "Memnite" for c in t.opp["battlefield"])
            else:
                t.forward(lambda: t.seat == 1 and t.view["stackCount"] == 1)
        pay(t, [c for c in colors if c not in ("C", "S")])
    before = t.own["handCount"], t.own["libraryCount"]
    played = t.use("hand", name)
    assert played["printingKey"] == KEYS[name]
    if name in _X:
        value = str(_X[name])
        t.choose(next(k for k, label in t.options.items() if label == value))
    _resolve(t, name, played, before)
    if name == "Pterafractyl":
        body = next(c for c in t.own["battlefield"] if c["name"] == name)
        assert (body["power"], body["toughness"]) == (2, 1)
    if name in ("Arc Lightning", "Ajani's Anguish", "Flame Wave"):
        assert t.opp["life"] == 40 - {"Arc Lightning": 3, "Ajani's Anguish": 1, "Flame Wave": 4}[name]
    if name == "The Meathook Massacre":
        assert "Memnite" in t.own["graveyard"] and t.opp["life"] == 39
    if name in _RESPONSES:
        assert "Memnite" in t.opp["graveyard"]
