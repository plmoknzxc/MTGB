"""Activate all 67 abilities after casting or playing their physical cards.

The fixed seed deals each helper in the opening hand. Use a second copy of
Wasteland Viper for bloodrush and put Endless One in graveyards by casting
it for X=0. Only mana abilities may resolve without a public stack item.
"""
from land_smoke import KEYS, table
from wave_protocol import _play, _resolve, _advance
from static_smoke import main, permanent


_MEMNITE = {2034, 2118, 2137, 2150, 2201, 2243, 2245, 2247, 2249, 2253, 2254, 2266,
            2373, 2379, 2397, 2403, 2430, 2440}
_FLYING = {2408, 2454}
_COMBAT = {2245, 2247, 2253, 2254, 2430}
_GRAVE = {2025, 2199, 2374}
_COST = {2008: "GG", 2042: "GGG", 2046: "GG", 2051: "GG", 2070: "GW", 2079: "G"*8,
         2088: "GGGG", 2092: "GGG", 2110: "GG", 2126: "R", 2137: "GGG", 2150: "B",
         2160: "GRR", 2177: "GGGG", 2199: "B", 2245: "G", 2247: "GW", 2249: "G"*7, 2251: "G",
         2266: "GR", 2288: "G", 2374: "GG", 2403: "B", 2408: "GRR", 2430: "GGW",
         2440: "GGG", 2455: "R"}
_MANA = {2008, 2025, 2028, 2034, 2035, 2043, 2046, 2054, 2075, 2086, 2230, 2280, 2288}


def check(name, spec):
    assert spec["lane"] == "use"
    seq = spec["fixture"]
    land = "Mana Confluence"
    pool = {name: 12, land: 48}
    helper = None
    if seq in _MEMNITE:
        helper = "Memnite"
    if seq in _FLYING:
        helper = "Ornithopter"
    if seq in {2239, 2327}:
        helper = "Murder"
    if seq in _GRAVE:
        helper = "Endless One"
    helper = {2046: "Swamp", 2051: "Bone Saw", 2086: "Authority of the Consuls",
              2088: "Forest", 2092: "Forest", 2210: "Goblin Piker", 2219: "Snow-Covered Forest",
              2221: "Snow-Covered Forest", 2321: "Bone Saw", 2455: "Wall of Wood"}.get(seq, helper)
    if seq == 2008:
        land = "Swamp"
        pool = {name: 12, land: 48}
    if helper:
        pool = {name: 12, helper: 12, land: 36}
    if seq == 2137:
        pool = {name: 12, helper: 12, "Forest": 12, land: 24}
    if seq == 2245:
        pool = {name: 24, helper: 12, land: 24}
    opponent = {"Endless One": 60} if seq == 2272 else None
    with table(pool, 1, life=40, opponent=opponent) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        _play(t, name, card, pool, land)
        _activate(t, name, seq, helper)


def _prepare(t, seq, helper):
    from pipeline_smoke import pay
    if seq == 2272:
        from evasion_smoke import play_other
        t.forward(lambda: t.seat == 2 and t.view["turn"] % 2 == 0 and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
        play_other(t, "Endless One")
        if t.request["kind"] == "dialog":
            t.choose(next(k for k, v in t.options.items() if v == "0"))
        next_turn = t.view["turn"]+1
        main(t, next_turn)
        assert "Endless One" in t.opp["graveyard"]
    else:
        main(t, t.view["turn"] + 2)
    if seq in {2046, 2088, 2092, 2219, 2221}:
        t.use("hand", helper)
        main(t, t.view["turn"] + 2)
    if seq in {2051, 2086, 2210, 2321, 2455}:
        pay(t, {2086: "W", 2210: "GR", 2455: "G"}.get(seq, ""))
        _resolve(t, helper, t.use("hand", helper))
    if seq in _GRAVE:
        t.use("hand", helper)
        t.choose(next(k for k, v in t.options.items() if v == "0"))
        main(t, t.view["turn"])
        assert helper in t.own["graveyard"]
    if seq == 2137:
        t.use("hand", "Forest")
        main(t, t.view["turn"]+2)


def _activate(t, name, seq, helper):
    from pipeline_smoke import pay
    _prepare(t, seq, helper)
    cost = _COST.get(seq, "")
    if seq in _COMBAT:
        t.forward(lambda: t.request["kind"] == "InputAttack")
        mid = permanent(t.own, "Memnite")["id"]
        t.choose(next(k for k in t.options if k.startswith(f"attack:{mid}:")))
        t.choose("ok")
        t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputPassPriority")
    for _ in range(8):
        if len(cost) <= sum(c["name"] == "Mana Confluence" and not c["tapped"] for c in t.own["battlefield"]):
            break
        if seq == 2008:
            break
        t.use("hand", "Mana Confluence")
        if len(cost) > sum(c["name"] == "Mana Confluence" and not c["tapped"] for c in t.own["battlefield"]):
            main(t, t.view["turn"]+2)
    if seq != 2008:
        pay(t, cost)
    before = t.own
    opponent = t.opp
    library = t.opp["libraryCount"]
    if seq in {2239, 2327}:
        pay(t, "GBB")
        t.use("hand", helper)
        t.choose("card:"+str(permanent(t.own, name)["id"]))
        main(t, t.view["turn"]+2)
        pay(t, "GW")
        source = t.use("graveyardCards", name)
    elif seq == 2245:
        source = t.use("hand", name)
        t.choose("choice:1")
    else:
        source = t.use("battlefield", name)
    assert source["printingKey"] == KEYS[name]
    if seq in {2272, 2110, 2126, 2148, 2150, 2160, 2189, 2197}:
        t.choose("player:2")
    if seq in {2112, 2113, 2168, 2177, 2251}:
        t.choose("card:"+str(source["id"]))
    if seq in (_MEMNITE-{2034, 2266}) | _FLYING | {2210, 2455}:
        t.choose("card:"+str(permanent(before, helper)["id"]))
    if seq in {2199, 2374}:
        t.choose("card:"+str(next(c["id"] for c in before["graveyardCards"] if c["name"] == helper)))
    if seq in {2215, 2232, 2235, 2315}:
        t.choose("card:"+str(before["hand"][0]["id"]))
    if seq in {2118, 2189, 2436, 2150, 2210, 2215, 2232, 2235, 2315}:
        t.choose("ok")
    seen = False
    for _ in range(24):
        if t.view["stackCount"]:
            for view in t.frame["views"]:
                assert any(s["source"]["printingKey"] == source["printingKey"] for s in view["stackItems"])
            seen = True
        if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
            break
        if seq in {2084, 2110} and t.request["kind"] == "InputSelectCardsFromList":
            cards = [c for c in t.request["options"] if c["id"].startswith("card:")]
            if sum(bool(c.get("selected")) for c in cards) < (3 if seq == 2110 else 1):
                t.choose(next(c["id"] for c in cards if not c.get("selected")))
                continue
        _advance(t)
    assert t.request["kind"] == "InputPassPriority" and t.view["stackCount"] == 0
    _effect(t, seq, name, helper, source, before, opponent, library, seen)


def _effect(t, seq, name, helper, source, before, opponent, library, seen):
    if seq in {2051, 2321}:
        assert t.own["libraryCount"] == before["libraryCount"]-1
    if seq == 2084:
        assert len(t.own["battlefield"]) == len(before["battlefield"])+1
    if seq == 2110:
        assert t.opp["libraryCount"] == library-3
    if seq == 2118:
        assert "PERSIST" in permanent(t.own, helper)["keywords"]
    if seq in {2137, 2245}:
        assert permanent(t.own, helper)["power"] == 2
    if seq in {2247, 2373}:
        assert any(c["name"] == helper for c in t.own["exileCards"])
    if seq == 2374:
        assert permanent(t.own, "Saproling Token")["power"] == 1
    if seq in {2219, 2235, 2251, 2315}:
        keyword = {2219: "FIRST_STRIKE", 2235: "FLYING", 2251: "INDESTRUCTIBLE", 2315: "INDESTRUCTIBLE"}[seq]
        assert keyword in permanent(t.own, name)["keywords"]
    if seq == 2199:
        assert any(c["name"] == helper for c in t.own["exileCards"])
    if seq == 2272:
        # A zero-toughness Endless One dies immediately on reentry.
        old = {c["id"] for c in opponent["graveyardCards"]}
        new = {c["id"] for c in t.opp["graveyardCards"]}
        assert len(old - new) == len(new - old) == 1
    if seq == 2239:
        assert any(c["name"] == name for c in t.own["hand"])
    if seq == 2327:
        assert permanent(t.own, name)["tapped"]
    if seq in _MANA:
        assert sum(t.own["manaPool"]) == (2 if seq == 2008 else 1) and not seen
    else:
        assert seen
    if seq in {2031, 2126, 2148, 2160, 2189, 2197}:
        assert t.opp["life"] == 40-{2148: 2, 2189: 3}.get(seq, 1)
    changes = {2042: (2, 0), 2070: (0, before["handCount"]), 2079: (2, 0), 2088: (1, 1),
             2092: (1, 0), 2112: (1, 1), 2113: (1, 1), 2168: (1, 1), 2177: (1, 1),
             2210: (2, 2), 2215: (-2, 0), 2221: (1, 1), 2232: (4, 4), 2266: (1, 0), 2326: (3, 3)}
    if seq in changes:
        body = permanent(t.own, name)
        assert (body["power"]-source["power"], body["toughness"]-source["toughness"]) == changes[seq]
    if seq in {2215, 2232, 2235, 2315}:
        assert t.own["handCount"] == before["handCount"]-1
    if seq in {2436, 2288}:
        assert t.own["handCount"] == before["handCount"]+1 and name in t.own["graveyard"]
    if seq == 2280:
        assert t.own["life"] == before["life"]+1
    if seq in {2243, 2150, 2397, 2403, 2249, 2379, 2253, 2254, 2430, 2408, 2454, 2455}:
        assert helper in t.own["graveyard"]
    if seq == 2201:
        assert t.own["libraryCount"] == before["libraryCount"]+1
    if seq == 2440:
        assert permanent(t.own, helper)["tapped"] and name in [c["name"] for c in t.own["hand"]]
