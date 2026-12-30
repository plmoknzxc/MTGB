"""Play from a real opening hand. Check both seats' stack identity and final zone."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from wave_protocol import _advance, _mana

_ALLY = {"Afterlife Insurance", "Battle of Wolf 359", "Birthday Escape", "Bombadil's Song",
         "Germination Practicum", "Heartfire", "Joraga Invocation", "Map the Wastes",
         "Phalanx Tactics", "Sigil Blessing", "Swell of Courage", "Tenacity", "To Arms!"}
_EXILED = {"Part the Waterveil", "Fantastic Elasticity", "Decorum Dissertation", "Germination Practicum"}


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


_AWAKEN = {"Earthen Arms": ("Forest", 7, 4),
           "Mire's Malice": ("Swamp", 6, 3),
           "Part the Waterveil": ("Island", 9, 6)}


def _awaken(name):
    land, cost, amount = _AWAKEN[name]
    with table({name: 12, land: 48}, 1, life=40, opponent={"Ornithopter": 60}) as t:
        for turn in range(1, 2*cost, 2):
            main(t, turn)
            t.use("hand", land)
        main(t, 2*cost + 1)
        target = t.own["battlefield"][-1]["id"]
        t.use("hand", name)
        t.choose(next(k for k, v in t.options.items() if "醒转" in v))
        if name == "Earthen Arms":
            # The same land can be both targets, receiving both sets of counters.
            t.choose(f"card:{target}")
            amount += 2
        if name == "Mire's Malice":
            t.choose("player:2")
        assert "醒转" in t.request["message"]
        t.choose(f"card:{target}")
        for view in t.frame["views"]:
            assert view["stackItems"][-1]["source"]["printingKey"] == KEYS[name]
        main(t, 2*cost + 1)
        for view in t.frame["views"]:
            body = next(c for c in view["players"][0]["battlefield"] if c["id"] == target)
            assert (int(body["power"]), int(body["toughness"])) == (amount, amount)
            if name == "Mire's Malice":
                assert view["players"][1]["handCount"] == 5


def check(name, spec):
    import tide_profiles
    from pipeline_smoke import pay
    row = tide_profiles.cases()[name]
    assert (spec["fixture"], spec["lane"]) == (row["seq"], "spell")
    if name in _AWAKEN:
        _awaken(name)
    land = "Mana Confluence"
    pool = {name: 10, "Memnite": 6, land: 44} if name in _ALLY else {name: 12, land: 48}
    opponent = "Island" if name == "Cryoclasm" else "Ornithopter"
    if name == "Ghastly Demise":
        opponent = "Memnite"
    sky = name == "Skywhaler's Shot"
    other = {"Forest": 36, "Nessian Courser": 24} if sky else {opponent: 60}
    with table(pool, 1, life=40, opponent=other) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        if name in _ALLY:
            t.use("hand", "Memnite")
            main(t, 1)
        x = 0 if name == "Disembowel" else 2
        colors = _mana({**card, "manaCost": card["manaCost"].replace("{X}", f"{{{x}}}")})
        replicate = name in {"Gigadrowse", "Pyromatics"}
        if replicate:
            colors *= 2
        if name == "Thunderherd Migration":
            colors.append("G")
        for i in range(len(colors)):
            if sky and i:
                t.forward(lambda: t.seat == 2 and t.view["turn"] == 2*i and t.view["phase"] == "MAIN1")
                play_other(t, "Forest")
            main(t, 2*i + 1)
            t.use("hand", land)
        turn = 2*len(colors)
        t.forward(lambda: t.seat == 2 and t.view["turn"] == turn and t.view["phase"] == "MAIN1")
        if sky:
            play_other(t, "Forest")
            play_other(t, "Nessian Courser")
        else:
            play_other(t, opponent)
        if name == "Ghastly Demise":
            t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList")
            t.choose("card:" + str(next(c["id"] for c in t.own["hand"] if c["name"] == land)))
            main(t, 7)
            assert t.own["graveyard"]
        else:
            main(t, turn + 1)
        pay(t, colors)
        assert t.use("hand", name)["id"] == card["id"]
        seen = looked = retargeted = False
        if replicate:
            assert "复制次数" in t.request["message"]
            assert set(t.options.values()) == {"0", "1", "取消"}
            t.choose("choice:1")
            t.choose("player:2" if name == "Pyromatics" else "card:" + str(t.opp["battlefield"][0]["id"]))
        for _ in range(96):
            if (name == "Down for Repairs" and not looked
                    and t.request["kind"] == "InputSelectCardsFromList"):
                assert t.seat == 1
                expected = t.frame["views"][1]["players"][1]["hand"]
                assert expected and set(t.options) == {"card:" + str(c["id"]) for c in expected}
                looked = True
            if any(s["source"]["name"] == name and s["kind"] == "spell" for s in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(s["kind"] == "spell" and s["source"]["printingKey"] == KEYS[name]
                               for s in view["stackItems"])
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                if replicate:
                    assert retargeted
                    if name == "Pyromatics":
                        assert t.opp["life"] == 39 and t.own["life"] == 35
                    else:
                        assert t.opp["battlefield"][0]["tapped"]
                if name == "Down for Repairs":
                    assert looked and t.opp["handCount"] == 6
                if name == "Amnesia":
                    assert t.opp["handCount"] == 0
                if name in {"Ghastly Demise", "Skywhaler's Shot"}:
                    assert not any(c["name"] == ("Nessian Courser" if sky else opponent)
                                   for c in t.opp["battlefield"])
                for view in t.frame["views"]:
                    player = view["players"][0]
                    if name in _EXILED:
                        assert any(c["printingKey"] == KEYS[name] for c in player["exileCards"])
                    else:
                        assert name in player["graveyard"]
                return
            if replicate and t.request["kind"] == "InputSelectTargets":
                assert not retargeted and "复制品" in t.request["message"]
                retargeted = True
                t.choose("player:1" if name == "Pyromatics" else "card:" + str(t.own["battlefield"][0]["id"]))
            elif name == "You Find the Villains' Lair" and not seen and "choice:1" in t.options:
                t.choose("choice:1")
            elif not seen and "{X}" in card["manaCost"] and str(x) in t.options.values():
                t.choose(next(k for k, v in t.options.items() if v == str(x)))
            else:
                _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))
