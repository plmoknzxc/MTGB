"""Exercise the spell fixtures with real two-seat decks, priority and payments."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from static_smoke import main, permanent
from wave_protocol import _advance, _mana, _resolve


_ATTACK = {2032, 2055, 2116, 2176, 2179, 2196, 2291, 2302, 2319, 2422}
_ENEMY = {2048, 2140, 2145, 2167, 2188, 2203, 2299, 2334, 2338, 2341, 2358, 2368,
          2382, 2400, 2417, 2437, 2441, 2451, 2452, 2472, 2494}
_BASICS = {2011: "Swamp", 2305: "Forest", 2318: "Forest", 2324: "Forest", 2329: "Forest",
           2331: "Plains", 2386: "Swamp", 2420: "Forest"}
_SEARCH = {2305: 2, 2318: 4, 2329: 2, 2388: 1, 2413: 1, 2420: 1}
_TOKENS = {
    2281: ("Cat", 2), 2285: ("Soldier", 2), 2317: ("Clue", 1), 2322: ("Rat", 2),
    2323: ("Ally", 2), 2324: ("Insect", 4), 2331: ("Ally", 5), 2382: ("Blood", 1),
    2384: ("Junk", 1), 2390: ("Clue", 1), 2393: ("Clue", 1), 2396: ("Clue", 1),
    2404: ("Clue", 1), 2410: ("Clue", 1), 2416: ("Clue", 1), 2417: ("Treasure", 1),
    2424: ("Food", 1), 2426: ("Clue", 1), 2427: ("Clue", 1), 2435: ("Bird", 1),
    2437: ("Wizard", 1), 2439: ("Clue", 1), 2450: ("Food", 1), 2467: ("Mutagen", 1),
    2478: ("Rat", 1), 2486: ("Clue", 1), 2487: ("Food", 1), 2493: ("Clue", 1),
}
_SHUFFLE = {2281, 2324, 2370, 2381, 2479}
_HELPERS = {
    2071: "Llanowar Elves",
    2122: "Isamaru, Hound of Konda",
    2149: "Fugitive Wizard",
    2164: "Ornithopter",
    2166: "Fugitive Wizard",
    2194: "Hissing Miasma",
    2342: "Hissing Miasma",
    2378: "Llanowar Elves",
    2389: "Isamaru, Hound of Konda",
    2416: "Rumbling Baloth",
    2450: "Ornithopter",
    2452: "Raging Goblin",
    2495: "Bone Saw",
}


def _resolve_spell(t, name, seq):
    stacked = False
    size = t.own["libraryCount"]
    for _ in range(96):
        if t.view["stackCount"]:
            if any(i["source"]["name"] == name for i in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(i["kind"] == "spell" and i["source"]["printingKey"] == KEYS[name]
                               for i in view["stackItems"])
                stacked = True
        elif t.request["kind"] == "InputPassPriority":
            assert stacked, name
            if seq in _SHUFFLE:
                assert name not in t.own["graveyard"] and t.own["libraryCount"] == size + 1
            else:
                assert name in t.own["graveyard"]
            return
        if t.request["kind"] == "InputSelectTargets" and not any(o.get("selected") for o in t.request["options"]):
            card = next((k for k in t.options if k.startswith("card:")), None)
            if seq in _ENEMY:
                for enemy in t.opp["battlefield"]:
                    key = f"card:{enemy['id']}"
                    if key in t.options:
                        card = key
                        break
            if card:
                t.choose(card)
                continue
        if seq in _SEARCH and t.request["kind"] == "InputSelectCardsFromList":
            options = [o for o in t.request["options"] if o["id"].startswith("card:")]
            fresh = [o for o in options if not o.get("selected")]
            if fresh and len(options) - len(fresh) < _SEARCH[seq]:
                t.choose(fresh[0]["id"])
                continue
        if "confirm-amount" in t.options:
            t.choose("confirm-amount")
            continue
        _advance(t)
    raise AssertionError((name, t.request["kind"], t.options))


def check(name, spec):
    from pipeline_smoke import pay

    assert spec["lane"] == "spell"
    seq = spec["fixture"]
    land = _BASICS.get(seq, "Mana Confluence")
    helper = _HELPERS.get(seq, "Memnite")
    count = 26 if seq == 2194 else 6
    pool = {name: 10, helper: count, land: 50-count}
    if seq in (2388, 2413):
        pool[land] -= 6
        pool["Forest"] = 6
    with table(pool, 1, life=40, opponent={"Memnite": 60} if seq in _ENEMY else None) as t:
        source = next(c for c in t.own["hand"] if c["name"] == name)
        assert source["printingKey"] == KEYS[name]
        colors = _mana(dict(source, manaCost=source["manaCost"].replace("{X}", "{2}")))
        spell_turn = 1
        lands = 0

        def build(required):
            nonlocal lands, spell_turn
            while lands < required:
                main(t, 1 + 2 * lands)
                t.use("hand", land)
                spell_turn = 1 + 2 * lands
                lands += 1

        for _ in range(2 if seq == 2194 else 1):
            ally = next(c for c in t.own["hand"] if c["name"] == helper)
            price = _mana(ally)
            build(len(price))
            pay(t, price)
            _resolve(t, helper, t.use("hand", helper))
            if price:
                spell_turn += 2
                main(t, spell_turn)
        build(len(colors))
        if seq in _ENEMY:
            t.forward(lambda: t.seat == 2 and t.view["turn"] == spell_turn + 1 and t.view["phase"] == "MAIN1")
            play_other(t, "Memnite")
            spell_turn += 2
            main(t, spell_turn)
        if seq in _ATTACK:
            if spell_turn == 1:
                main(t, 3)
            unit = permanent(t.own, helper)
            t.forward(lambda: t.request["kind"] == "InputAttack")
            t.choose(f"attack:{unit['id']}:player:2")
            t.choose("ok")
            t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputPassPriority")
        if seq not in _BASICS:
            pay(t, colors)
        played = t.use("hand", name)
        assert played["id"] == source["id"]
        if "{X}" in source["manaCost"]:
            t.choose(next(k for k, label in t.options.items() if label == "2"))
        before = {c["id"] for c in t.own["battlefield"]}
        _resolve_spell(t, name, seq)
        if seq in _TOKENS:
            kind, number = _TOKENS[seq]
            tokens = [c for c in t.own["battlefield"] if c.get("token")]
            assert len(tokens) == number, (name, tokens)
            assert all(c["tokenSourcePrintingKey"] == KEYS[name] and kind in c["currentType"]
                       for c in tokens), tokens
        if seq == 2286:
            assert sum(t.own["manaPool"]) == 2
        if seq in (2358, 2368, 2451, 2452):
            assert helper in t.own["graveyard"] and "Memnite" in t.opp["graveyard"]
        if seq in _SEARCH:
            searched = [c for c in t.own["battlefield"] if c["id"] not in before]
            assert len(searched) == _SEARCH[seq]
            assert all(c["name"] == "Forest" and c["tapped"] for c in searched)

