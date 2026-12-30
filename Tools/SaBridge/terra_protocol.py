"""Two real clients must agree on the public stack and final destination.

A Terra row's "trigger" lane selects its interaction harness. The source
zone on resolution is determined by the card, not by that harness.
"""
from dawn_response import _setup
from delta_static_protocol import colors
from delta_spell_protocol import LAND, KEYS, table, play_other, pay
from static_smoke import main
from wave_protocol import _advance, _resolve

TALENTS = {"Elspeth's Talent", "Teferi's Talent", "Vivien's Talent",
           "Rowan's Talent", "Liliana's Talent"}
LOOPS = {"Dance with Calamity", "Trade Secrets", "Forbidden Ritual",
         "Game of Chaos", "Lim-Dûl's Vault"}
SETUPS = {
    "Garruk the Slayer": ("Omniscience", "GGGGGGGUUU"),
    "Champion of the Weird": ("Raging Goblin", "R"),
    "Spellweaver Volute": ("Shock", "R"),
    "Power Leak": ("Glorious Anthem", "GWW"),
    "Stolen Uniform": ("Bone Saw", ""),
    "New Blood": ("Vampire Lacerator", "B"),
    "Enchantment Alteration": ("Holy Strength", "W"),
    "Hulk's Thunderclap": ("Memnite", ""),
    "Hyperion's Atomic Vision": ("Llanowar Elves", "G"),
    "Titan's Presence": ("Memnite", ""),
    "Rewrite Regrets": ("Endless One", ""),
    "Sinister Waltz": ("Endless One", ""),
    "Choreographed Sparks": ("Shock", "R"),
    "Increasing Vengeance": ("Shock", "R"),
    "Volcanic Offering": ("Memnite", ""),
    "Transcendence": ("Memnite", ""),
    "Jace Reawakened": ("Memnite", ""),
    "Spider-Man 2099": ("Memnite", ""),
    "Ovinomancer": ("Memnite", ""),
    "Kroxa, Titan of Death's Hunger": ("Memnite", ""),
    "Acererak the Archlich": ("Memnite", ""),
    "Rousing Refrain": ("Memnite", ""),
    "Space Beleren": ("Memnite", ""),
    "Shahrazad": ("Memnite", ""),
    "Perch Protection": ("Memnite", ""),
}
SETUPS.update({n: ("Tibalt, the Fiend-Blooded", "RR") for n in TALENTS})
SETUPS.update({n: ("Memnite", "") for n in LOOPS})
ENEMY = {"Hulk's Thunderclap", "New Blood", "Enchantment Alteration",
         "Titan's Presence", "Stolen Uniform", "Volcanic Offering"}
OWN_STACK = {"Choreographed Sparks", "Increasing Vengeance"}
RESPONSE = {
    "Commandeer": (14283, "Shock", "Mountain", 1),
    "Countersculpt": (14218, "Runeclaw Bear", "Forest", 2),
    "Reverberation": (14283, "Lava Spike", "Mountain", 1),
    "Return the Favor": (14283, "Shock", "Mountain", 1),
    "Display of Power": (14283, "Shock", "Mountain", 1),
    "Sudden Substitution": (14283, "Shock", "Mountain", 1),
    "Interdict": (14324, "Prodigal Sorcerer", "Island", 3),
    "Chef's Kiss": (14283, "Shock", "Mountain", 1),
    "Brazen Bluff": (14283, "Shock", "Mountain", 1),
    "Mages' Contest": (14218, "Runeclaw Bear", "Forest", 2),
}


def _done(t, name, key, zone, previous):
    for view in t.frame["views"]:
        us = view["players"][0]
        if zone == "hand":
            assert us["handCount"] == previous
        else:
            assert any(c["printingKey"] == key for c in us[zone]), (name, zone)
    if zone == "hand":
        assert sum(c["printingKey"] == key for c in t.own["hand"]) >= 1
    if name == "Game of Chaos":
        assert abs(t.own["life"] - t.opp["life"] + 3) == 2
    if name == "Acererak the Archlich":
        assert not any(c["printingKey"] == key for c in t.own["battlefield"])


def _cast(t, row, stack=None):
    name = row["name"]
    key = KEYS[name]
    previous = t.own["handCount"]
    t.use("hand", name)
    seen = False
    for _ in range(220):
        items = [s for s in t.view["stackItems"] if s["kind"] == "spell"
                 and s["source"]["printingKey"] == key]
        if items and not seen:
            for v in t.frame["views"]:
                spell, = [s for s in v["stackItems"] if s["kind"] == "spell"
                          and s["source"]["printingKey"] == key]
                assert spell["source"]["name"] == name
                if stack is not None:
                    assert any(o.get("stackId") == stack for o in spell["targets"]), (name, spell["targets"])
            seen = True
        if seen and name == "Shahrazad":
            # Both players mulligan in the subgame. Passing until the short
            # opposing library runs out must restore the original match.
            if not any(c["printingKey"] == key for c in t.own["graveyardCards"]):
                _advance(t)
                continue
            assert t.opp["life"] == 30 and t.own["life"] == 58
        if seen and not t.view["stackCount"] and t.request.get("kind") == "InputPassPriority":
            zone = "graveyardCards" if row["category"] == "spell" else "battlefield"
            if name in {"Ovinomancer", "Kroxa, Titan of Death's Hunger"}:
                zone = "graveyardCards"
            if name in {"Rousing Refrain", "Perch Protection"}:
                zone = "exileCards"
            if name == "Acererak the Archlich":
                zone = "hand"
            _done(t, name, key, zone, previous)
            return
        if not seen and stack is not None and f"stack:{stack}" in t.options:
            t.choose(f"stack:{stack}")
            stack_key = f"stack:{stack}"
            if name == "Display of Power" and stack_key in t.options and "ok" in t.options:
                t.choose("ok")
            continue
        if seen and name in LOOPS:
            decline = next((k for k, v in t.options.items() if v in ("否", "不支付", "不再重复")
                            or k == "no"), None)
            if decline:
                t.choose(decline)
                continue
        _advance(t)
    raise AssertionError((name, t.request.get("kind"), t.options))


def _respond(row):
    name = row["name"]
    kind, foe, land, needed = RESPONSE[name]
    pool = {name: 12, LAND: 48}
    if name == "Sudden Substitution":
        pool = {name: 12, "Memnite": 12, LAND: 36}
    with table(pool, 1, life=55, opponent={land: 36, foe: 24}) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        cost = colors(card)
        if name in {"Countersculpt", "Return the Favor"}:
            cost += ["G"]
        if "Memnite" in pool:
            main(t, 1)
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
        original = _setup(t, kind, cost, foe, land, needed)
        pay(t, cost)
        _cast(t, row, original)


def _with_support(row):
    name = row["name"]
    helper, mana = SETUPS[name]
    opponent = {"Memnite": 60} if name in ENEMY else None
    if name == "Volcanic Offering":
        opponent = {LAND: 30, "Memnite": 30}
    pool = {name: 12, helper: 12, LAND: 36}
    if name == "Garruk the Slayer":
        pool = {name: 6, helper: 6, LAND: 48}
    if name == "Sinister Waltz":
        pool = {name: 10, helper: 24, LAND: 26}
    if name == "Stolen Uniform":
        pool = {name: 10, helper: 10, "Memnite": 10, LAND: 30}
    if name == "Shahrazad":
        opponent = {"Memnite": 15}
    with table(pool, 1, life=20 if name == "Transcendence" else 60, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        cost = [] if name == "Garruk the Slayer" else colors(card)
        turns = max(1, len(cost) + len(mana))
        if name in {"Jace Reawakened", "Spider-Man 2099"}:
            turns = 4
        for i in range(turns):
            main(t, 2*i + 1)
            t.use("hand", LAND)
            if i == 0 and opponent:
                t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
                if name == "Volcanic Offering":
                    play_other(t, LAND)
                play_other(t, "Memnite")
        if name == "Stolen Uniform":
            main(t, 2*turns + 1)
            _resolve(t, "Memnite", t.use("hand", "Memnite"))
        if name in {"Rewrite Regrets", "Sinister Waltz"}:
            for i in range(3 if name == "Sinister Waltz" else 1):
                t.use("hand", helper)
                for _ in range(32):
                    if len(t.own["graveyardCards"]) == i + 1:
                        break
                    _advance(t)
                assert len(t.own["graveyardCards"]) == i + 1
        elif name not in {"Titan's Presence", "Volcanic Offering"}:
            pay(t, mana)
            support = t.use("hand", helper)
            if helper == "Shock":
                t.choose("player:2")
            if name in OWN_STACK:
                t.forward(lambda: t.seat == 1 and t.view["stackCount"] == 1)
                item, = t.view["stackItems"]
                assert item["source"]["name"] == helper
                pay(t, cost)
                return _cast(t, row, item["id"])
            _resolve(t, helper, support)
        if name == "Hyperion's Atomic Vision":
            main(t, 2*turns + 1)
            t.use("battlefield", helper)
        pay(t, cost)
        _cast(t, row)


def check(name, row, spec):
    assert row["name"] == name and row["seq"] == spec["fixture"] and row["lane"] == spec["lane"]
    from terra_combat_protocol import CARDS, check as combat
    if name in CARDS:
        return combat(name,spec)
    if name in RESPONSE:
        return _respond(row)
    if name in SETUPS:
        return _with_support(row)
    if row.get("setup"):
        return NotImplemented
    from lunar_protocol import check as ordinary
    return ordinary(name, dict(spec, lane="spell" if row["category"] == "spell" else "trigger"))
