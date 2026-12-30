"""Two-seat worker regressions for the tabletop printings.

Use registered cards only. The separate four-player table_effects scenarios
cover rules and combinations that are not visible in this protocol.
"""
import json
import re
from functools import lru_cache
from pathlib import Path

from conspiracy_smoke import game
from delta_spell_protocol import LAND, KEYS, mana_colors, pay, play_other
from land_smoke import Table, deck
from static_smoke import main, permanent
from wave_protocol import _advance

ROCK = "Memnite"
BUILD = "Joyride Rigger"
SILVER = "Cogmentor"
SUBGAME = {"Enter the Dungeon": 5, "The Countdown Is at One": 1}
OPEN = {
    "Complaints Clerk", "Deadbeat Attendant", "Dee Kay, Finder of the Lost",
    "Discourtesy Clerk", "Goblin Blastronauts", "Monitor Monitor", "Petting Zookeeper",
    "Rad Rascal", "Ride Guide", "Seasoned Buttoneer", "Soul Swindler",
    "Spinnerette, Arachnobat", "Squirrel Squatters", "The Most Dangerous Gamer",
    "Coming Attraction", "Command Performance", "Step Right Up",
}
ASSEMBLE = {
    BUILD, "Steady-Handed Mook", "Garbage Elemental", "Chipper Chopper",
    "Finders, Keepers", "First Pick", "Spell Suck", "Incite Insight",
    "Steamfloggery", "Midlife Upgrade", "Steamflogger of the Month",
}
# Use a printed zero-cost helper as a legal target or sacrifice.
ALLY = {
    "Cardboard Carapace", "Chipper Chopper", "Ensoul Ring", "Organ Harvest",
    "You're in Command", "Sarah's Wings", "Wrath of Sod", "The Muckslinger Gang",
    "The Battle of Dragon Brothers", "Orcish Catapult", "Falling Star", "Planequake",
    "Noble Banneret", "Sword of Dungeons & Dragons", "Killer Cosplay", "Leisure Bicycle",
    "Strategy, Schmategy", "Aerial Toastmaster", "Phila, Unsealed", "Look at Me, I'm the DCI",
    "Faerie Dragon", "Whimsy",
}
ENEMY = {
    "Angelic Rocket", "Bumbling Pangolin", "Feisty Stegosaurus", "Stinging Scorpion",
    "Brazen Boarding", "Blinding Radiance", "Spell Suck", "The Grand Tour",
    "Finders, Keepers", "First Pick", "Season's Beatings", "Skyshroud Ambush",
    "AWOL", "Timmerian Fiends", "Bronze Tablet", "Frogkin Kidnapper",
    "Herald of Vengeance", "Joven and Chandler", "Aswan Jaguar",
}
HELP = {
    "Ass Whuppin'": (SILVER, "G"),
    "Phyrexian Adapter": ("Incubob", "GB"),
    "Skyshroud Ambush": ("Runeclaw Bear", "GG"),
    "War of the Spark": ("Shriekdiver", None),
    "Coming Attraction": ("Forest", None),
    "Graveyard Dig": ("Street Wraith", None),
    "The Countdown Is at One": ("Shock", None),
    "Midlife Upgrade": (BUILD, "GGGG"),
    "Steamflogger of the Month": (BUILD, "GGGG"),
    "Cogmentor": (BUILD, "GGGG"),
    "Clock of DOOOOOOOOOOOOM!": (BUILD, "GGGG"),
    "Garruk, Wrath of the Wilds": ("Runeclaw Bear", None),
    "Steamflogger Boss": (SILVER, "G"),
    "Smuggler Captain": (ROCK, None),
    "Border Guardian": (SILVER, None),
    "Spatula of the Ages": (SILVER, None),
    "Valko Indorian, Researcher": (ROCK, None),
    "Fluros of Myra's Marvels": (ROCK, None),
    "Myra the Magnificent": ("Shock", None),
    "Steamflogger Service Rep": ("Raging Goblin", None),
}
DRAFT = {
    "Cogwork Grinder": dict(names=["Island", "Forest", ROCK]),
    "Noble Banneret": dict(names=[ROCK]),
    "Smuggler Captain": dict(names=[ROCK]),
    "Spire Phantasm": dict(guessed=True),
    "Regicide": dict(colors=["R", "G", "W"]),
}
EXILE_SETUP = {"Arcane Savant", "Caller of the Untamed"}
RESERVE = {
    "Arcane Savant": ("Divination", 1),
    "Caller of the Untamed": (ROCK, 1),
    "Cardboard Carapace": ("Cardboard Carapace", 2),
    "Frontier Explorer": ("Plains", 1),
    "Mountain Mover": ("Mountain", 1),
    "Wizened Arbiter": ("Savannah Lions", 1),
}


@lru_cache(None)
def _auxiliary(kind, count):
    rows = Path(__file__).with_name("variants").joinpath("special.jsonl")
    cards = [r["printings"][0] for r in map(json.loads, rows.read_text(encoding="utf8").splitlines())
             if r["kind"] == kind][:count]
    assert len(set(cards)) == count
    return cards


def _start(name, key, helper, script):
    # Auxiliary decks consume shuffle draws. With seed 819 the first hand
    # includes main-deck slots 17 and 26 after 10 Attractions, or 5 and 25
    # after 15 Contraptions. Put the two setup piles across those slots.
    attraction = "OpenAttraction" in script
    contraption = "Contraption" in script or helper == BUILD
    copies = 20 if attraction else 12
    cards = {key: copies, KEYS[LAND]: 60 - copies}
    if helper:
        count = 8 if attraction else 15 if contraption else 12
        cards = {key: copies, KEYS[helper]: count, KEYS[LAND]: 60 - copies - count}
    own = deck(cards)
    if name == "Wild Crocodile":
        own = deck({key: copies, KEYS[LAND]: 60 - copies - 1, KEYS["Forest"]: 1})
    if name in DRAFT:
        own["draftSetup"] = dict(seat=1, notes=[dict(name=name, **DRAFT[name])])
    if name in RESERVE:
        extra, copies = RESERVE[name]
        own["sideboard"] = deck({key if extra == name else KEYS[extra]: copies})["cards"]
    if attraction:
        own["attractionDeck"] = _auxiliary("Attraction", 10)
    if contraption:
        own["contraptionDeck"] = _auxiliary("Contraption", 15)
    foe = deck({KEYS["Island"]: 60})
    if name in ENEMY:
        foe = deck({KEYS[ROCK]: 60})
    if name in SUBGAME:
        foe = deck({KEYS[ROCK]: 15})
    if name == "Falling Star":
        # Vary the opposing shuffle so the seeded toss hits its aim point.
        foe = deck({KEYS["Island"]: 58})
    if name in {"Backdraft", "Suffocation", "Regicide"}:
        other = {"Backdraft": "Lava Spike", "Suffocation": "Shock", "Regicide": "Raging Goblin"}
        foe = deck({KEYS["Mountain"]: 30, KEYS[other[name]]: 30})
    if name == "Command the Chaff":
        foe["sideboard"] = deck({KEYS[ROCK]: 1})["cards"]
    return game("draft" if name in DRAFT or name in EXILE_SETUP else "none", [own, foe])


def _quiet(t):
    return t.request.get("kind") == "InputPassPriority" and not t.view["stackCount"]


def _settle(t, name, aim=None):
    for _ in range(64):
        if _quiet(t):
            return
        if aim and aim in t.options and "ok" not in t.options:
            t.choose(aim)
        else:
            _advance(t)
    raise AssertionError((name, t.request["kind"], t.options))


def _foe(t, turn):
    t.forward(lambda: t.seat == 2 and t.view["turn"] == turn and t.view["phase"] == "MAIN1"
              and _quiet(t))


def _setup(t, name, card, helper, charge):
    x = 2 if name == "Incite Insight" else 1
    colors = mana_colors(card, x)
    if card["land"]:
        colors = []
    turns = max(1, len(colors), len(charge or ""))
    if name == "The Keeper of the Yellow Hat":
        turns = 8
    if name in {"Regicide", "Distract"}:
        turns = 2
    for i in range(1, turns + 1):
        main(t, 2*i - 1)
        if not card["land"] or name == "Nearby Planet":
            t.use("hand", LAND)
        if i == 1 and name in ENEMY - {"Spell Suck", "Frogkin Kidnapper"}:
            _foe(t, 2)
            play_other(t, ROCK)
            if name == "Season's Beatings":
                _foe(t, 2)
                play_other(t, ROCK)
        if i == 1 and name in {"Regicide", "Distract"}:
            _foe(t, 2)
            play_other(t, "Mountain" if name == "Regicide" else "Island")
            if name == "Regicide":
                play_other(t, "Raging Goblin")
    if helper and charge is not None:
        pay(t, charge)
        t.use("hand", helper)
        _settle(t, helper)
        if charge:
            main(t, 2*turns + 1)
    if name == "Graveyard Dig":
        t.use("hand", helper)
        _settle(t, name)
        assert helper in t.own["graveyard"]
    if name == "Nearby Planet":
        main(t, 3)
        pay(t, "G")
    if name in {"Backdraft", "Suffocation", "Spell Suck", "AWOL", "Herald of Vengeance"}:
        _foe(t, 2*turns)
        if name == "Spell Suck":
            play_other(t, ROCK)
        elif name in {"Backdraft", "Suffocation"}:
            play_other(t, "Mountain")
            play_other(t, "Lava Spike" if name == "Backdraft" else "Shock")
            if "player:1" in t.options:
                t.choose("player:1")
        else:
            t.forward(lambda: t.request["kind"] == "InputAttack")
            t.choose("attack-all")
            t.choose("ok")
        if name == "Herald of Vengeance":
            main(t, 2*turns + 1)
            assert t.own["life"] == 19
        else:
            t.forward(lambda: t.seat == 1 and t.view["stackCount"] == int(name == "Spell Suck"))
    pay(t, colors)



def _cast(t, row, key):
    name = row["name"]
    old_hand = {c["id"] for c in t.own["hand"]}
    hand = t.use("hand", name)
    assert hand["printingKey"] == key
    if name == "Command Performance":
        choices = {value: k for k, value in t.options.items() if k.startswith("choice:")}
        assert len(choices) == 6, choices
        t.choose(choices["打开游乐设施、获得两张门票"])
    seen = row["kind"] == "land"
    subgame = False
    picked = None
    for _ in range(320):
        if not seen and any(s["kind"] == "spell" and s["source"]["printingKey"] == key
                            for s in t.view["stackItems"]):
            for view in t.frame["views"]:
                spell, = [s for s in view["stackItems"] if s["kind"] == "spell"
                          and s["source"]["printingKey"] == key]
                assert spell["source"]["name"] == name and spell["source"]["id"] == hand["id"]
                assert spell["castFrom"] == "Hand" and spell["controllerSeat"] == 1
                if name == "Spell Suck":
                    original, = [s for s in view["stackItems"] if s["source"]["name"] == ROCK]
                    assert spell["targets"][0]["stackId"] == original["id"]
                if spell["hasXValue"]:
                    assert spell["xValue"] == (2 if name == "Incite Insight" else 1), spell
            seen = True
        if seen and name in SUBGAME and name not in t.own["graveyard"]:
            subgame |= t.view["turn"] == 1 and t.own["life"] == t.opp["life"] == SUBGAME[name]
            if "keep" in t.options:
                t.choose("keep")
            else:
                _advance(t)
            continue
        if seen and _quiet(t):
            if name in SUBGAME:
                assert subgame
            if name == "Booster Tutor":
                assert picked is not None
                gained, = [c for c in t.own["hand"] if c["id"] not in old_hand]
                assert (gained["name"], gained["printingKey"]) == picked
                assert all(not v["players"][0]["commandCards"] for v in t.frame["views"])
            return
        if not seen and t.request["kind"] == "dialog" and (
                "X" in t.request["message"] or name == "Midlife Upgrade"):
            value = str(2 if name == "Incite Insight" else 1)
            choice = next((k for k, v in t.options.items() if v == value or v == "X = " + value), None)
            if choice:
                t.choose(choice)
                continue
        if seen and name in {"Angelic Rocket", "Bumbling Pangolin"} and any(
                k.startswith("card:") for k in t.options) and t.request["kind"] != "InputPassPriority":
            target = "card:" + str(permanent(t.opp, ROCK)["id"])
            if target in t.options and not t.request.get("selectedCount"):
                t.choose(target)
            else:
                _advance(t)
        elif name == "Face to Face" and "choice:2" in t.options:
            t.choose("choice:0" if t.seat == 1 else "choice:2")
        elif name == "Fluros of Myra's Marvels" and "choice:10" in t.options:
            assert "choice:0" not in t.options
            t.choose("choice:1")
        elif name == "Look at Me, I'm the DCI" and t.request["message"] == "指定牌名":
            t.choose(next(o["id"] for o in t.request["options"] if o.get("cardName") == ROCK))
        elif name == "Booster Tutor" and picked is None and t.request["kind"] == "InputSelectCardsFromList":
            choices = [k for k in t.options if k.startswith("card:")]
            assert t.seat == 1 and len(choices) == 15, t.options
            for v in t.frame["views"]:
                revealed = {"card:" + str(c["id"]): (c["name"], c["printingKey"])
                            for c in v["players"][0]["commandCards"] if c["markerKind"] == "booster"}
                assert set(revealed) == set(choices) and len(set(revealed.values())) == 15
                if picked is None:
                    picked = revealed[choices[7]]
                assert revealed[choices[7]] == picked
            t.choose(choices[7])
        elif name in {"Organ Harvest", "Enter the Dungeon", "Coming Attraction", "Arcane Savant",
                      "Command the Chaff", "Graveyard Dig", "Wizened Arbiter", "Smuggler Captain",
                      "War of the Spark"} and (
                t.request["kind"] == "InputSelectCardsFromList" and
                sum(bool(o.get("selected")) for o in t.request["options"]) < (2 if name == "Enter the Dungeon" else 1)
                and any(k.startswith("card:") for k in t.options)):
            t.choose(next(o["id"] for o in t.request["options"]
                          if o["id"].startswith("card:") and not o.get("selected")))
        elif name == "Shoe Tree" and "choice:2" in t.options:
            t.choose("choice:2")
        elif name in {"Sarah's Wings", "The Grand Tour"} and not seen and t.request["kind"] == "InputSelectTargets":
            owner = t.own if name == "Sarah's Wings" else t.opp
            t.choose("card:" + str(permanent(owner, ROCK)["id"]))
        elif name in {"Distract", "Darkpact"} and not seen and t.request["kind"] != "InputPassPriority":
            targets = t.opp["battlefield"] if name == "Distract" else t.opp["commandCards"]
            target = "card:" + str(targets[0]["id"])
            if target in t.options:
                t.choose(target)
            else:
                _advance(t)
        else:
            _advance(t)
    raise AssertionError((name, seen, t.request["kind"], t.options))


def _public(t, row, key, before):
    name = row["name"]
    zone = "graveyardCards" if row["kind"] == "spell" else "battlefield"
    if name in {"Once More with Feeling", "Command the Chaff"}:
        zone = "exileCards"
    if name == "Spark Fiend" and name in t.own["graveyard"]:
        zone = "graveyardCards"
    for view in t.frame["views"]:
        a, b = view["players"]
        assert any(c["printingKey"] == key and c["name"] == name for c in a[zone]), (name, zone)
        if name == "Adorable Kitten":
            assert 1 <= a["life"] - before[0]["life"] <= 6
        if name == "Big Boa Constrictor":
            assert 1 <= before[1]["life"] - b["life"] <= 6
        if name == "Dirty Rat":
            assert b["handCount"] == before[1]["handCount"] - 1
        if name == "Numbing Jellyfish":
            assert 1 <= sum(old["libraryCount"] - new["libraryCount"]
                            for old, new in zip(before, (a, b))) <= 6
        if name in {"Feisty Stegosaurus", "Stinging Scorpion"}:
            assert b["graveyard"] == before[1]["graveyard"] + [ROCK]
        if name == "Gnome-Made Engine":
            token, = [c for c in a["battlefield"] if "Gnome" in c["currentType"].split()]
            assert token["power"] == token["toughness"] == 1
        if name in OPEN:
            opened = [c for c in a["battlefield"] if "Attraction" in c["currentType"]]
            assert len(opened) == (2 if name == "Step Right Up" else 1), opened
            assert all(c["printingKey"] in _auxiliary("Attraction", 10) for c in opened)
            if name == "Command Performance":
                assert [c["count"] for c in a["counters"] if c["kind"] == "TICKET"] == [2]
        if name in ASSEMBLE and key not in {"UST/82c", "UST/82d"}:
            built = [c for c in a["battlefield"] if "Contraption" in c["currentType"]]
            if name == "Steamfloggery":
                assert 1 <= len(built) <= 6
            else:
                assert len(built) == (2 if name in {"Incite Insight", "Midlife Upgrade",
                                                    "Steamflogger of the Month"} else 1), built
            assert all(c["printingKey"] in _auxiliary("Contraption", 15) for c in built)
            if name == "Midlife Upgrade":
                original, = [c for c in before[0]["battlefield"] if "Contraption" in c["currentType"]]
                assert original["id"] not in {c["id"] for c in built}
        if name == "Garbage Elemental":
            body = permanent(a, name)
            assert body["toughness"] == {"UST/82b": 1, "UST/82c": 2, "UST/82d": 3}[key]
            if key == "UST/82c":
                # The two dice differ by one in this seeded fixture.
                goblin, = [c for c in a["battlefield"] if "Goblin" in c["currentType"]]
                assert goblin["power"] == goblin["toughness"] == 1
            if key == "UST/82d":
                assert 1 <= before[1]["life"] - b["life"] <= 6
        if name == "You're in Command":
            assert permanent(a, ROCK)["commander"]
        if name in {"Finders, Keepers", "First Pick", "Spell Suck", "Brazen Boarding",
                    "Herald of Vengeance", "Skyshroud Ambush"}:
            assert b["graveyard"] == before[1]["graveyard"] + [ROCK]
            assert all(c["name"] != ROCK for c in b["battlefield"])
        if name == "Brazen Boarding":
            assert any(c["creature"] and c["name"] == "Corsair Captain" for c in a["battlefield"])
        if name == "Blinding Radiance":
            assert permanent(b, ROCK)["tapped"]
        if name == "Regicide":
            assert b["graveyard"] == ["Raging Goblin"]
        if name == "AWOL":
            assert permanent(before[1], ROCK)["attacking"]
            assert not b["battlefield"] and not b["exileCards"] and b["graveyard"] == before[1]["graveyard"]
        if name in {"Once More with Feeling", "Mine, Mine, Mine!"}:
            for p in (a, b):
                if name == "Once More with Feeling":
                    assert p["handCount"] == 7 and p["life"] == 10 and not p["battlefield"]
                else:
                    assert not p["libraryCount"] and p["handCount"] >= 50
        if name in {"Amulet of Quoz", "Bronze Tablet", "Contract from Below", "Demonic Attorney",
                    "Darkpact", "Rebirth", "Jeweled Bird", "Tempest Efreet", "Timmerian Fiends"}:
            assert [len(p["commandCards"]) for p in before] == [1, 1]
            expected = {"Contract from Below": [2, 1], "Demonic Attorney": [2, 2],
                        "Darkpact": [2, 0], "Rebirth": [2, 2]}
            assert [len(p["commandCards"]) for p in (a, b)] == expected.get(name, [1, 1])
        if name == "Demonic Attorney":
            assert [p["libraryCount"] - q["libraryCount"] for p, q in zip(before, [a,b])] == [1, 1]
        if name == "Contract from Below":
            assert before[0]["libraryCount"] - a["libraryCount"] == 8 and a["handCount"] == 7
        if name == "Rebirth":
            assert a["life"] == 20 and before[0]["life"] < 20
        if name == "Ogre Painbringer":
            assert [p["life"] - q["life"] for p, q in zip(before, [a,b])] == [3, 3]
        if name == "The Grand Tour":
            assert permanent(b, ROCK)["id"] != permanent(before[1], ROCK)["id"]
        if name == "Look at Me, I'm the DCI":
            assert all(c["name"] != ROCK for c in a["battlefield"])
            assert before[0]["libraryCount"] > a["libraryCount"]
        if name == "Backdraft":
            assert before[0]["life"] == 15 and b["life"] == 19
        if name == "Suffocation":
            assert before[0]["life"] == 16 and b["life"] == 16
        if name == "Booster Tutor":
            assert a["handCount"] == before[0]["handCount"] and not a["sideboardCards"]
        if name == "Enter the Dungeon":
            assert a["libraryCount"] + 2 == before[0]["libraryCount"]
        if name == "Enthrall":
            assert len(b["graveyard"]) == len(before[1]["graveyard"]) + 1
            assert b["handCount"] + 1 == before[1]["handCount"]
        if name == "Face to Face":
            assert b["life"] == 15
        if name == "Season's Beatings":
            assert b["graveyard"] == before[1]["graveyard"] + [ROCK, ROCK]
        if name == "Ass Whuppin'":
            assert SILVER in a["graveyard"]
        if name in {"Planequake", "Orcish Catapult", "Organ Harvest", "Chipper Chopper",
                    "The Battle of Dragon Brothers"}:
            assert ROCK in a["graveyard"]
        if name == "Organ Harvest":
            assert a["manaPool"][2] == 2
        if name == "Whimsy":
            assert a["manaPool"] == [0, 0, 3, 0, 0, 0]
        if name == "Falling Star":
            assert ROCK in a["graveyard"]
        if name == "Strategy, Schmategy":
            assert a["graveyard"].count(LAND) == 2 and not any(c["land"] for c in a["battlefield"])
            assert permanent(a, ROCK)
        if name == "Wrath of Sod":
            body = permanent(a, ROCK)
            assert body["land"] and not body["creature"]
            assert body["power"] == body["toughness"] == 0
            # Colorless Memnite has no colored mana ability to display or activate.
            assert not body["currentRules"] and "card:" + str(body["id"]) not in t.options
        if name == "Ensoul Ring":
            assert not permanent(a, "Sol Ring")["creature"]
        if name == "Sarah's Wings":
            assert "FLYING" in permanent(a, ROCK)["keywords"]
        if name == "Coming Attraction":
            assert permanent(a, "Forest")["tapped"]
        if name == "Distract":
            assert permanent(b, "Island")["tapped"]
        if name == "Incubob":
            assert any("Incubator" in c["currentType"] for c in a["battlefield"])
        if name == "Relics of the Rubblebelt":
            assert any(c["name"].endswith(" Signet") and c["tapped"] for c in a["battlefield"])
        if name == "Ornate Imitations":
            assert len(a["battlefield"]) == len(before[0]["battlefield"]) + 1
        if name in {"Skyshroud Ambush", "Distract", "Spire Phantasm", "Smuggler Captain"}:
            assert a["libraryCount"] + 1 == before[0]["libraryCount"]
        if name == "Arcane Savant":
            assert a["libraryCount"] + 2 == before[0]["libraryCount"]
        if name == "Command the Chaff":
            claimed = permanent(a, ROCK)
            assert claimed["ownerSeat"] == 2 and claimed["printingKey"] == KEYS[ROCK]
            assert not b["sideboardCards"]
        if name == "Graveyard Dig":
            assert "Street Wraith" not in a["graveyard"] and a["handCount"] == before[0]["handCount"]



def _body(t, name, script):
    c = permanent(t.own, name)
    if c["creature"] and name not in {
        "Chipper Chopper", "Cogwork Grinder", "Elvish Impersonators", "Kharis & The Beholder",
        "Bringer of Green Zenith's Twilight", "P-Joven and Chandler", "Noble Banneret",
        "Shoe Tree", "The Most Dangerous Gamer",
    }:
        stats = re.search(r"^PT:(\d+)/(\d+)", script, re.M)
        if name == "Mother Kangaroo":
            assert 2 <= c["power"] == c["toughness"] <= 7
        elif name == "Shaggy Camel":
            assert c["power"] == c["toughness"] == 4
        elif name == "Voracious Vacuum":
            assert c["power"] == c["toughness"] == 2
        elif stats:
            assert (c["power"], c["toughness"]) == tuple(map(int, stats.groups())), c
    keywords = re.findall(r"^K:(Flying|Haste|Reach|Trample|Vigilance|Deathtouch|Menace)$",
                          script.split("AlternateMode:")[0], re.M)
    assert {k.upper() for k in keywords} <= set(c["keywords"]), c
    if name in {'"Lifetime" Pass Holder', "Nearby Planet", "Bronze Tablet"}:
        assert c["tapped"]
    if name in {"Cogwork Grinder", "Chipper Chopper", "Bringer of Green Zenith's Twilight"}:
        assert (c["power"], c["toughness"]) == (3, 3)
    if name == "1996 World Champion":
        assert c["power"] == c["toughness"] == t.opp["life"]
    if name == "Elvish Impersonators":
        assert 1 <= c["power"] <= 6 and 1 <= c["toughness"] <= 6
    if name == "Shoe Tree":
        assert c["power"] == c["toughness"] == 5
    if name == "B.O.B. (Bevy of Beebles)":
        assert len([x for x in t.own["battlefield"] if "Beeble" in x["currentType"]]) == 4
    if name in {"Noble Banneret", "Cardboard Carapace", "The Muckslinger Gang"}:
        other = permanent(t.own, ROCK)
        assert other["power"] == other["toughness"] == {
            "Noble Banneret": 2, "Cardboard Carapace": 3, "The Muckslinger Gang": 4,
        }[name]
    if name == "Phyrexian Adapter":
        incubator, = [c for c in t.own["battlefield"] if "Incubator" in c["currentType"]]
        assert set("Food Blood Clue Treasure Powerstone".split()) <= set(incubator["currentType"].split())
    if name == "Steamflogger Boss":
        other = permanent(t.own, SILVER)
        assert other["power"] == 2 and "HASTE" in other["keywords"]
    if name == "War of the Spark":
        assert permanent(t.own, "Shriekdiver")
    if name == "Lydari Druid":
        assert all(c["landTypesChanged"] for c in t.own["battlefield"] if c["land"])
    if name == "The Mystical Archive":
        assert t.own["exileCount"] == 1 and t.opp["exileCount"] == 0
    if name == "Mirrored Lotus":
        assert permanent(t.opp, name)
    if name == "Frogkin Kidnapper":
        assert t.opp["exileCount"] == 1
    if name == "The Covert Blue Mage":
        assert any("Equipment" in c["currentType"] for c in t.own["battlefield"])
    if name in {"Kharis & The Beholder", "The Keeper of the Yellow Hat"}:
        assert any(not c["land"] and c["name"] != name for c in t.own["battlefield"])
    if name == "Lupine Harbingers":
        assert c["power"] == c["toughness"] == 4 and {"TRAMPLE", "HASTE"} <= set(c["keywords"])


def _printing(name, row, key):
    helper, charge = HELP.get(name, (ROCK, "") if name in ALLY else (None, None))
    script = row.get("variants", {}).get(key, row["script"])
    with _start(name, key, helper, script) as proc:
        t = Table(proc, 1)
        for _ in range(100):
            if t.seat == 1 and t.view["phase"] == "MAIN1" and _quiet(t):
                break
            if "keep" in t.options:
                t.choose("keep")
            elif (name in EXILE_SETUP and t.request["kind"] == "InputSelectCardsFromList"
                  and not t.request["selectedCount"] and any(k.startswith("card:") for k in t.options)):
                t.choose(next(k for k in t.options if k.startswith("card:")))
            else:
                _advance(t)
        else:
            raise AssertionError((name, t.request))
        card = next(c for c in t.own["hand"] if c["name"] == name)
        if name in EXILE_SETUP:
            assert t.own["exileCount"] == 1
        assert card["printingKey"] == key
        _setup(t, name, card, helper, charge)
        before = t.view["players"]
        _cast(t, row, key)
        _public(t, row, key, before)
        if row["kind"] != "spell" and any(c["printingKey"] == key for c in t.own["battlefield"]):
            _body(t, name, script)
        _after(t, name)


def check(name, row, spec):
    assert (name, row["seq"], row["lane"]) == (row["name"], spec["fixture"], spec["lane"])
    assert KEYS[name] in row["printings"]
    if "replay_printing" in spec:
        assert spec["replay_printing"] == KEYS[name]
        _printing(name, row, KEYS[name])
        return
    for key in row["printings"]:
        _printing(name, row, key)



def _after(t, name):
    if name == "Fluros of Myra's Marvels":
        host = permanent(t.own, name)
        t.use("hand", ROCK)
        _settle(t, name, "card:" + str(host["id"]))
        for view in t.frame["views"]:
            changed = permanent(view["players"][0], name)
            assert changed["id"] == host["id"] and changed["power"] == changed["toughness"] == 1
            assert "Artifact" in changed["currentType"]
        main(t, t.view["turn"] + 2)
        restored = permanent(t.own, name)
        assert restored["id"] == host["id"] and (restored["power"], restored["toughness"]) == (3, 4)
    if name in {"Myra the Magnificent", "Valko Indorian, Researcher", "Steamflogger Service Rep"}:
        helper, _ = HELP[name]
        if name != "Valko Indorian, Researcher":
            main(t, t.view["turn"] + 2)
            pay(t, "RG" if name == "Steamflogger Service Rep" else "R")
        t.use("hand", helper)
        _settle(t, name, "player:2")
        if name == "Myra the Magnificent":
            assert t.opp["life"] == 18 and any("Attraction" in c["currentType"] for c in t.own["battlefield"])
        elif name == "Steamflogger Service Rep":
            assert any("Contraption" in c["currentType"] for c in t.own["battlefield"])
        else:
            assert "Enchantment" in permanent(t.own, helper)["currentType"]
            assert permanent(t.own, name)["power"] == 3
    if name in {"Aswan Jaguar", "Celestial Vault", "Caller of the Untamed",
                "Cosmic Sovereign", "Steamflogger Temp", "Faerie Dragon"}:
        turn = t.view["turn"]
        needed = {"Aswan Jaguar": "GG", "Celestial Vault": "W", "Caller of the Untamed": "",
                  "Cosmic Sovereign": "R", "Steamflogger Temp": "GGGGGG", "Faerie Dragon": "GGG"}[name]
        if name == "Cosmic Sovereign":
            for _ in range(100):
                if t.view["turn"] == turn + 2 and t.view["phase"] == "MAIN1" and _quiet(t):
                    break
                _advance(t)
            else:
                raise AssertionError(t.request)
        else:
            main(t, turn + 2)
        for missing in range(len(needed) - sum(c["land"] for c in t.own["battlefield"]), 0, -1):
            t.use("hand", LAND)
            if missing > 1:
                main(t, t.view["turn"] + 2)
        body = permanent(t.own, name)
        foe = t.opp
        pay(t, needed)
        t.use("battlefield", name)
        _settle(t, name)
        if name == "Aswan Jaguar":
            assert t.opp["graveyard"] == foe["graveyard"] + [ROCK]
            assert not t.opp["battlefield"]
        if name == "Celestial Vault":
            assert t.own["exileCount"] == 1
        if name == "Caller of the Untamed":
            assert permanent(t.own, ROCK)["power"] == 1
        if name == "Cosmic Sovereign":
            assert permanent(t.own, name)["power"] == body["power"] + 1
        if name == "Steamflogger Temp":
            assert any("Contraption" in c["currentType"] for c in t.own["battlefield"])
        if name == "Faerie Dragon":
            assert t.own["manaPool"] == [0, 0, 3, 0, 0, 0]
    if name in {"Border Guardian", "Spatula of the Ages"}:
        main(t, t.view["turn"] + 2)
        if name == "Border Guardian":
            pay(t, "G")
            t.use("hand", SILVER)
            _settle(t, name)
            assert permanent(t.own, name)["power"] == 2
        else:
            pay(t, "GGGG")
            t.use("battlefield", name)
            for _ in range(32):
                if _quiet(t):
                    break
                if t.request["kind"] == "InputSelectCardsFromList" and not t.request["selectedCount"]:
                    t.choose("card:" + str(next(c["id"] for c in t.own["hand"] if c["name"] == SILVER)))
                else:
                    _advance(t)
            assert _quiet(t) and name in t.own["graveyard"]
        assert permanent(t.own, SILVER)["printingKey"] == KEYS[SILVER]
    if name == "1996 World Champion":
        turn = t.view["turn"] + 2
        t.forward(lambda: t.view["turn"] == turn and t.view["phase"] == "UPKEEP" and t.seat == 1)
        choices = [o for o in t.request["options"] if o.get("card", {}).get("zone") == "Library"]
        assert choices and all(o["card"]["name"] == name for o in choices)
        key = choices[0]["card"]["printingKey"]
        held = t.own["handCount"]
        t.choose(choices[0]["id"])
        assert t.request["sourceCard"]["zone"] == "Library"
        t.choose("choice:0")
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        t.choose(next(k for k in t.options if k.startswith("card:")))
        t.choose("confirm-cards")
        _settle(t, name)
        assert held and not t.own["hand"] and len(t.own["graveyard"]) == held
        main(t, turn)
        drawn, = t.own["hand"]
        assert drawn["name"] == name and drawn["printingKey"] == key
    if name in {"Brass Infiniscope", "Jeweled Bird", "Buzzing Whack-a-Doodle",
                "Personal Decoy", "Dungeon Master", "Ersta, Friend to All",
                "Svega, the Unconventional", "Charged Conjuration", "Drake Stone"}:
        a, b = t.view["players"]
        t.use("battlefield", name)
        _settle(t, name, "player:2")
        if name == "Brass Infiniscope":
            assert t.own["manaPool"] == [0, 0, 0, 0, 0, 2]
        if name == "Jeweled Bird":
            assert len(t.own["commandCards"]) == 1 and t.own["commandCards"][0]["name"] == name
            assert t.own["graveyard"] == [a["commandCards"][0]["name"]]
            assert t.own["handCount"] == a["handCount"] + 1
        if name == "Buzzing Whack-a-Doodle":
            assert t.opp["life"] == b["life"] - 2
        if name == "Personal Decoy":
            assert t.own["life"] == a["life"] + 1
        if name == "Dungeon Master":
            assert any("Skeleton" in c["currentType"] for c in t.opp["battlefield"])
        if name in {"Ersta, Friend to All", "Svega, the Unconventional"}:
            assert any(c["creature"] and c["power"] == c["toughness"] == 1 for c in t.own["battlefield"])
        if name == "Charged Conjuration":
            assert t.own["handCount"] == a["handCount"] + 1 and name in t.own["graveyard"]
        if name == "Drake Stone":
            assert t.own["libraryCount"] + 1 == a["libraryCount"] and t.own["handCount"] == a["handCount"]
            assert t.opp["handCount"] + 1 == b["handCount"]
    if name in {"Suffocation", "Shadowheart, Sharran Cleric", "The Keeper of Dark Pacts",
                "The Countdown Is at One"}:
        a, b = t.view["players"]
        main(t, t.view["turn"] + (1 if name == "Suffocation" else 2))
        if name == "Suffocation":
            assert t.own["libraryCount"] + 2 == a["libraryCount"]
        if name == "Shadowheart, Sharran Cleric":
            assert t.own["life"] + 1 == a["life"] and t.opp["life"] + 1 == b["life"]
        if name == "The Keeper of Dark Pacts":
            assert t.own["life"] + 1 == a["life"] and t.own["libraryCount"] + 2 == a["libraryCount"]
        if name == "The Countdown Is at One":
            pay(t, "R")
            t.use("hand", "Shock")
            _settle(t, name, "player:2")
            assert t.opp["life"] == b["life"] - 4
    if name in {"Andrios, Roaming Explorer", "Anina, Natural Parallelist",
                "The Rebellious Intelligence", "Joven and Chandler", "Aerial Toastmaster",
                "Bronze Tablet", "Tempest Efreet", "Timmerian Fiends"}:
        main(t, t.view["turn"] + 2)
        fee = {"Joven and Chandler": "RRR", "Aerial Toastmaster": "GGGW",
               "Bronze Tablet": "GGGG", "Timmerian Fiends": "BBB"}.get(name, "")
        pay(t, fee)
        before = t.opp
        t.use("battlefield", name)
        _settle(t, name)
        if name in {"Andrios, Roaming Explorer", "The Rebellious Intelligence"}:
            assert t.own["manaPool"] == [1, 1, 1, 1, 1, 0]
        if name == "Anina, Natural Parallelist":
            assert t.own["manaPool"] == [0, 1, 0, 0, 1, 0]
        if name == "Joven and Chandler":
            assert permanent(t.own, ROCK)["ownerSeat"] == 2
        if name == "Aerial Toastmaster":
            assert ROCK in t.own["graveyard"] and any("Contraption" in c["currentType"] for c in t.own["battlefield"])
        if name in {"Bronze Tablet", "Tempest Efreet"}:
            assert t.opp["life"] == before["life"] - 10 and name in t.own["graveyard"]
        if name == "Timmerian Fiends":
            assert len(t.opp["commandCards"]) == 2 and name in t.own["graveyard"]
    if name in {"Quick Fixer", "Earl of Squirrel", "Goblin Bowling Team", "Sly Spy",
                "The Magic Bandit", "Oyaminartok, Polar Werebear", "Xyru Specter"}:
        main(t, t.view["turn"] + 2)
        creature = permanent(t.own, name)
        prior_graveyard = t.opp["graveyard"]
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        assert permanent(t.own, name)["attacking"]
        for _ in range(80):
            if t.view["phase"] == "MAIN2" and _quiet(t):
                break
            _advance(t)
        else:
            raise AssertionError((name, t.request))
        extra = 20 - t.opp["life"] - creature["power"]
        if name in {"Sly Spy", "Goblin Bowling Team"}:
            assert 1 <= extra <= 6
        else:
            assert extra == 0
        if name == "Quick Fixer":
            assert any("Attraction" in c["currentType"] for c in t.own["battlefield"])
        if name == "Earl of Squirrel":
            assert sum("Squirrel" in c["currentType"] and c["power"] == 2 for c in t.own["battlefield"]) == 4
        if name == "The Magic Bandit":
            assert t.opp["exileCount"] == 1
        if name == "Oyaminartok, Polar Werebear":
            assert any("Food" in c["currentType"] for c in t.own["battlefield"])
        if name == "Xyru Specter":
            assert t.opp["graveyard"] == prior_graveyard + ["Island"]

