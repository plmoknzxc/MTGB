"""Batch 217 two-seat spell casts with battlefield and graveyard targets."""
from dawn_response import _opposing_turn
from delta_static_protocol import colors
from evasion_smoke import play_other
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main
from wave_protocol import _advance, _resolve

LAND = "Mana Confluence"
BOT = "Memnite"
DEAD = "Street Wraith"

# a,b are our creatures, x,y theirs, d/e the respective graveyards, l a basic land.
CARDS = {
    "Allies at Last": "abx",
    "Alpha Brawl": "x",
    "Animate Dead": "d",
    "Assemble from Parts": "d",
    "Bind to Secrecy": "e",
    "Brokers' Safeguard": "a",
    "Carom": "ax",
    "Caught in the Crossfire": "",
    "Cauldron Dance": "d",
    "Clash of the Eikons": "ax",
    "Cloud's Limit Break": "x",
    "Coiling Rebirth": "d",
    "Combo Attack": "abx",
    "Common Goal": "ax",
    "Compel Brutality": "ax",
    "Coordinated Clobbering": "ax",
    "Craterous Stomp": "x",
    "Divine Smite": "x",
    "Dose of Dawnglow": "d",
    "Final Showdown": "",
    "Friendly Rivalry": "ax",
    "From the Catacombs": "d",
    "Fulgent Distraction": "xy",
    "Gaea's Balance": "",
    "Graceful Takedown": "xa",
    "Great Train Heist": "",
    "Grim Contest": "ax",
    "Honest Work": "x",
    "Immortal Obligation": "e",
    "Into the Flood Maw": "x",
    "Last Night Together": "ab",
    "Longstalk Brawl": "ax",
    "Mandate of Peace": "",
    "Metamorphic Blast": "x",
    "Mirror Universe Intrusion": "x",
    "Peerless Recycling": "d",
    "Ray of Command": "x",
    "Reign of Chaos": "lx",
    "Retribution": "xy",
    "Rush of Dread": "p",
    "Shifting Grift": "ax",
    "Signature Slam": "ax",
    "Special Move": "xap",
    "Surgical Extraction": "d",
    "Survivors' Bond": "d",
    "The Last Agni Kai": "ax",
    "Trash the Town": "a",
    "Winds of Abandon": "x",
}

EXTRA = {
    "Assemble from Parts": "GBB",
    "Caught in the Crossfire": "G",
    "Final Showdown": "G",
    "Great Train Heist": "GGR",
    "Metamorphic Blast": "G",
    "Rush of Dread": "G",
    "Shifting Grift": "GG",
    "Trash the Town": "GG",
}


def _prepare(t, name, targets, cost):
    if "d" in targets:
        t.use("hand", DEAD)
        t.choose("choice:0")
        t.forward(lambda: DEAD in t.own["graveyard"] and not t.view["stackCount"])
    if name in {"Brokers' Safeguard", "Final Showdown"}:
        t.use("hand", LAND)
        pay(t, "W")
        _resolve(t, "Healer's Hawk", t.use("hand", "Healer's Hawk"))
    elif "a" in targets or name == "Great Train Heist":
        for _ in range(2 if "b" in targets else 1):
            _resolve(t, BOT, t.use("hand", BOT))
    _opposing_turn(t, 2)
    if "e" in targets:
        play_other(t, DEAD)
        t.choose("choice:0")
        t.forward(lambda: DEAD in t.opp["graveyard"] and not t.view["stackCount"])
    elif name == "Reign of Chaos":
        play_other(t, "Plains")
        play_other(t, "Elite Vanguard")
    elif "x" in targets or name in {"Rush of Dread", "Caught in the Crossfire", "Final Showdown"}:
        for _ in range(2 if "y" in targets or name == "Alpha Brawl" else 1):
            play_other(t, BOT)
            _opposing_turn(t, 2)
    for turn in range(len(cost) + int(name == "Gaea's Balance")):
        main(t, 3 + turn * 2)
        t.use("hand", LAND)
    if name == "Great Train Heist":
        t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        t.forward(lambda: t.seat == 1 and t.view["phase"] == "MAIN2")
    if name == "Cloud's Limit Break":
        t.forward(lambda: t.seat == 2 and t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        main(t, t.view["turn"] + 1)
    if name in {"Cauldron Dance", "Mandate of Peace", "Special Move"}:
        t.forward(lambda: t.seat == 1 and t.view["phase"] == "COMBAT_BEGIN"
                  and t.request["kind"] == "InputPassPriority")
    pay(t, cost)


def _targets(t, pattern):
    ids = {}
    for p, letters, grave in [(t.own, "ab", "d"), (t.opp, "xy", "e")]:
        if grave in pattern:
            ids[grave] = p["graveyardCards"][0]["id"]
        cards = [c for c in p["battlefield"] if c["name"] in {BOT, "Elite Vanguard", "Healer's Hawk"}]
        ids.update({letter: c["id"] for letter, c in zip(letters, cards)})
    if "l" in pattern:
        ids["l"] = next(c["id"] for c in t.opp["battlefield"] if c["name"] == "Plains")
    return ["player:2" if ch == "p" else "card:" + str(ids[ch]) for ch in pattern]


def _result(t, name, before, targets):
    own, opponent = t.own, t.opp
    ours = [c for c in own["battlefield"] if c["creature"]]
    theirs = [c for c in opponent["battlefield"] if c["creature"]]
    if name in {
        "Allies at Last", "Alpha Brawl", "Caught in the Crossfire",
        "Clash of the Eikons", "Cloud's Limit Break", "Combo Attack",
        "Common Goal", "Compel Brutality", "Coordinated Clobbering",
        "Craterous Stomp", "Friendly Rivalry", "Graceful Takedown",
        "Grim Contest", "Longstalk Brawl", "Retribution", "Rush of Dread",
        "Signature Slam", "Special Move", "The Last Agni Kai",
    }:
        expected = 2 if name in {"Alpha Brawl", "Retribution"} else 1
        assert opponent["graveyard"].count(BOT) == before["graveyard"].count(BOT) + expected
        assert not any(c["name"] == BOT for c in theirs)
        if name == "Coordinated Clobbering":
            assert ours[0]["tapped"]
        if name in {"Clash of the Eikons", "Grim Contest", "The Last Agni Kai"}:
            assert BOT in own["graveyard"]
        if name == "Signature Slam":
            assert ours[0]["power"] == 2
    elif name in {"Animate Dead", "Cauldron Dance", "Coiling Rebirth", "Dose of Dawnglow", "From the Catacombs"}:
        assert any(c["name"] == DEAD for c in ours) and DEAD not in own["graveyard"]
    elif name == "Immortal Obligation":
        assert any(c["name"] == DEAD for c in theirs)
    elif name == "Assemble from Parts":
        assert targets[0] in t.options, t.options
        t.choose(targets[0])
        for _ in range(18):
            if not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                break
            _advance(t)
        assert any(c["power"] == c["toughness"] == 4 for c in t.own["battlefield"])
    elif name in {"Bind to Secrecy", "Peerless Recycling", "Survivors' Bond"}:
        assert own["handCount"] == before["hand"]
        assert any(c["name"] == DEAD for c in own["hand"])
    elif name == "Carom":
        assert own["handCount"] == before["hand"] and own["libraryCount"] == before["library"] - 1
    elif name == "Brokers' Safeguard":
        assert ours[0]["name"] == "Healer's Hawk" and ours[0]["id"] != int(targets[0][5:])
    elif name == "Divine Smite":
        assert not theirs and opponent["graveyard"] == before["graveyard"]
    elif name == "Final Showdown":
        assert not ours[0]["keywords"] and before["keywords"]
    elif name == "Fulgent Distraction":
        assert len(theirs) == 2 and all(c["tapped"] for c in theirs)
    elif name == "Gaea's Balance":
        assert own["graveyard"].count(LAND) == 5
    elif name == "Great Train Heist":
        assert before["tapped"] and not ours[0]["tapped"]
    elif name == "Honest Work":
        assert theirs[0]["tapped"] and theirs[0]["name"] == "Humble Merchant"
    elif name == "Into the Flood Maw":
        assert opponent["handCount"] == before["opponent_hand"] + 1 and not theirs
    elif name == "Mandate of Peace":
        assert t.view["phase"] == "MAIN2"
    elif name == "Metamorphic Blast":
        assert (theirs[0]["power"], theirs[0]["toughness"]) == (0, 1)
    elif name == "Mirror Universe Intrusion":
        assert len(ours) == len(theirs) == 1 and ours[0]["power"] == theirs[0]["power"]
    elif name == "Ray of Command":
        assert ours[0]["id"] == int(targets[0][5:]) and not theirs
    elif name == "Reign of Chaos":
        assert not theirs and "Elite Vanguard" in opponent["graveyard"]
        assert opponent["graveyard"].count("Plains") == before["graveyard"].count("Plains") + 1
    elif name == "Shifting Grift":
        assert [theirs[0]["id"], ours[0]["id"]] == [int(k[5:]) for k in targets]
    elif name == "Surgical Extraction":
        assert any(c["name"] == DEAD for c in own["exileCards"]) and DEAD not in own["graveyard"]
    elif name in {"Last Night Together", "Trash the Town"}:
        assert len(ours) == len(targets) and all(c["power"] == 3 for c in ours)
    elif name == "Winds of Abandon":
        assert any(c["name"] == BOT for c in opponent["exileCards"]) and not theirs
    else:
        raise AssertionError(name)


def _cast(t, name, targets):
    helper = next((c for c in t.own["battlefield"] if c["creature"]), {})
    before = dict(hand=t.own["handCount"], library=t.own["libraryCount"],
                  opponent_hand=t.opp["handCount"], graveyard=t.opp["graveyard"],
                  tapped=helper.get("tapped"), keywords=helper.get("keywords"))
    selected = []
    used = t.use("hand", name)
    assert used["printingKey"] == KEYS[name]
    seen = False
    for _ in range(54):
        spell = next((s for s in t.view["stackItems"] if s["kind"] == "spell"
                      and s["source"]["printingKey"] == KEYS[name]), None)
        if spell:
            assert selected == targets
            assert [f"{x['kind']}:{x['id']}" for x in spell["targets"]] == targets
            seen = True
            for view in t.frame["views"]:
                other = next(s for s in view["stackItems"] if s["id"] == spell["id"])
                assert other["source"]["printingKey"] == KEYS[name] and other["targets"] == spell["targets"]
        elif seen and not t.view["stackCount"] and t.request.get("kind") == "InputPassPriority":
            zone = "graveyardCards"
            if name in {"Animate Dead", "Honest Work"}:
                zone = "battlefield"
            elif name == "Mandate of Peace":
                zone = "exileCards"
            for view in t.frame["views"]:
                assert any(c["printingKey"] == KEYS[name] for c in view["players"][0][zone]), (name, zone)
            return _result(t, name, before, targets)
        options = t.options
        if (seen and name == "Surgical Extraction" and "confirm-cards" in options
                and targets[0] in options and not any(o.get("selected") for o in t.request["options"])):
            t.choose(targets[0])
        elif not seen and name == "Caught in the Crossfire" and "choice:1" in options:
            t.choose("choice:1")
        elif not seen and len(selected) < len(targets) and targets[len(selected)] in options:
            key = targets[len(selected)]
            selected.append(key)
            t.choose(key)
        else:
            _advance(t)
    raise AssertionError((name, t.request["kind"], t.options))


def check(name, spec):
    pattern = CARDS[name]
    other = {DEAD: 60} if "e" in pattern else {BOT: 60}
    if name == "Reign of Chaos":
        other = {"Plains": 36, "Elite Vanguard": 24}
    if name in {"Brokers' Safeguard", "Final Showdown"}:
        pool = {name: 12, "Healer's Hawk": 12, LAND: 36}
    elif "b" in pattern:
        pool = {name: 8, BOT: 24, LAND: 28}
    elif "d" in pattern:
        pool = {name: 12, DEAD: 12, LAND: 36}
    else:
        pool = {name: 12, BOT: 12, LAND: 36}
    with table(pool, 1, life=60, opponent=other) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        cost = colors(card) + list(EXTRA.get(name, ""))
        _prepare(t, name, pattern, cost)
        _cast(t, name, _targets(t, pattern))
