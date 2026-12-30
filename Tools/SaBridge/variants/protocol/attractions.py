"""Open the registered Attraction, or assemble a Contraption and actually crank it."""
from wire import (INDEX, ROWS, KEYS, cards, config, deck, entries, key, launch, main,
                  public_stack, quiet, same)

DRIVER = {"Attraction": ("Deadbeat Attendant", "Swamp", 2),
          "Contraption": ("Joyride Rigger", "Forest", 4)}
FIELD = {"Attraction": "attractions", "Contraption": "contraptions"}
MIN = {"Attraction": 10, "Contraption": 15}
YARD = {"Haunted House", "Lackey Recycler", "Refibrillator", "Guest List"}
ROCK = "Memnite"


def basics(kind, n=None):
    return [r["printings"][0] for r in ROWS if r["kind"] == kind][:(n or MIN[kind])]


def register(kind, physical=None, four=False):
    driver, land, _ = DRIVER[kind]
    row = INDEX[physical] if physical else None
    limited = bool(physical)
    seats = 4 if four else 2
    # Limited allows repeated names. The top card will always have the exact
    # requested printing, independent of the shuffle. No scripted cards.
    if limited:
        keys = [physical] * (3 if kind == "Attraction" else 1)
    else:
        keys = basics(kind)
    reserve_helper = "Street Wraith" if row and row["name"] in YARD else ROCK
    own = cards({driver: 18, reserve_helper: 12, land: 30})
    own[FIELD[kind]] = entries(keys)
    enemies = [cards({ROCK: 60}) for _ in range(seats - 1)]
    if four:
        # Exercise Commander registration too, with normal 100-card totals.
        own = cards({driver: 22, ROCK: 12, land: 65})
        own[FIELD[kind]] = entries(keys)
        enemies = [cards({ROCK: 99}) for _ in range(3)]
        for d in [own, *enemies]:
            d["commanders"] = entries([KEYS["Kenrith, the Returned King"]])
    return config([own, *enemies], "commander" if four else "draft" if limited else "none")


def have(t, who, zone, name):
    return [c for c in t.player(who)[zone] if c["name"] == name]


def cast(t, name):
    who = t.seat
    hand_card = next(c for c in have(t, who, "hand", name) if key(c) in t.options)
    t.choose(key(hand_card))
    t.reach(lambda: any(s["kind"] == "spell" and s["source"]["id"] == hand_card["id"]
                        for s in t.view["stackItems"]), limit=15)
    for v in t.views:
        item, = [s for s in v["stackItems"] if s["source"]["id"] == hand_card["id"]
                 and s["kind"] == "spell"]
        assert item["controllerSeat"] == who and item["castFrom"] == "Hand"
        assert item["source"]["printingKey"] == KEYS[name]


def prepare(t, kind, name):
    driver, land, needed = DRIVER[kind]
    cycle = name in YARD
    t.reach(lambda: main(t))
    for _ in range(24):
        if have(t, 1, "hand", land):
            t.play(KEYS[land])
        if cycle and have(t, 1, "hand", "Street Wraith"):
            t.play(KEYS["Street Wraith"])
            t.reach(lambda: main(t))
            assert "Street Wraith" in t.player(1)["graveyard"]
            cycle = False
        if have(t, 1, "hand", ROCK) and not have(t, 1, "battlefield", ROCK):
            cast(t, ROCK)
            t.reach(lambda: main(t))
        if (not cycle and have(t, 1, "hand", driver) and len(have(t, 1, "battlefield", land)) >= needed
                and have(t, 2, "battlefield", ROCK)):
            cast(t, driver)
            return
        turn = t.view["turn"]
        for _ in range(300):
            if main(t) and t.view["turn"] > turn:
                break
            if main(t, 2) and not have(t, 2, "battlefield", ROCK):
                cast(t, ROCK)
            elif t.seat == 1 and t.view["phase"] == "CLEANUP" and "ok" not in t.options:
                # Always preserve an unplayed driver and a missing cycling helper.
                held = t.player(1)["hand"]
                drop = [key(c) for c in held if sum(x["name"] == c["name"] for x in held) > 1]
                t.step(drop)
            else:
                t.step()
        else:
            raise AssertionError("could not reach next main phase")
    raise AssertionError(("fixture never assembled", name))


def open_card(t, kind, cfg, physical, proof):
    is_gear = kind == "Contraption"
    count_field = FIELD[kind][:-1] + "DeckCount"
    initial = len(cfg["decks"][0][FIELD[kind]])
    for v in t.views:
        assert v["players"][0][count_field] == initial
        assert all(p[count_field] == 0 for p in v["players"][1:])
    chose = False
    for _ in range(80):
        if main(t):
            break
        if is_gear and "choice:2" in t.options and "曲柄槽" in t.options["choice:0"]:
            assert not chose and t.seat == 1
            assert [t.options["choice:" + str(i)] for i in range(3)] == ["曲柄槽 1", "曲柄槽 2", "曲柄槽 3"]
            if len(cfg["decks"]) == 4:
                t.reject("choice:0", seat=3)
            t.choose("choice:0")
            chose = True
        else:
            t.step()
    assert main(t) and chose == is_gear
    printed, = [c for c in t.player(1)["battlefield"] if kind in c["currentType"]]
    actual = printed["printingKey"]
    permitted = cfg["decks"][0][FIELD[kind]]
    assert actual in {e["setCode"] + "/" + e["collectorNumber"] for e in permitted}
    if physical:
        assert actual == physical
    obj = same(t, "battlefield", 1, actual)
    for v in t.views:
        assert v["players"][0][count_field] == initial - 1
        assert all(p[count_field] == 0 for p in v["players"][1:])
    assert obj["zone"] == "Battlefield" and obj["ownerSeat"] == 1
    assert obj[kind.lower()] is True
    assert not obj.get("attraction" if is_gear else "contraption")
    if is_gear:
        assert obj["sprocket"] == 1 and not obj.get("attractionLights")
        proof["sprocket"] = 1
    else:
        lights = INDEX[actual]["lights"][actual]
        assert obj["attractionLights"] == lights and not obj.get("sprocket")
        proof["lights"] = lights
    proof["opened"] = actual
    return obj


def visit(t, obj, proof):
    physical = obj["printingKey"]
    name = obj["name"]
    gear = INDEX[physical]["kind"] == "Contraption"
    cranked = False
    start = t.view["turn"]
    for _ in range(2300):
        if public_stack(t, physical, "trigger"):
            assert not gear or cranked
            assert t.view["turn"] > start and t.view["turnSeat"] == 1
            proof["trigger"] = [t.view["turn"], t.view["phase"], physical]
            break
        if gear and t.request["kind"] == "InputSelectCardsFromList" and key(obj) in t.options:
            assert t.seat == 1 and not cranked and "转动" in t.request["message"]
            assert all(v["players"][0]["crankCounter"] == 1 for v in t.views)
            if len(t.views) == 4:
                t.reject(key(obj), seat=2)
            t.choose(key(obj))
            if t.request["kind"] == "InputSelectCardsFromList":
                assert any(o["id"] == key(obj) and o.get("selected") for o in t.request["options"])
                t.choose("ok" if "ok" in t.options else "confirm-cards")
            cranked = True
        elif t.request["kind"] == "InputSelectTargets":
            preferred = [key(c) for c in have(t, 1, "battlefield", DRIVER[INDEX[physical]["kind"]][0])]
            if name == "Sundering Fork":
                preferred = [key(c) for c in have(t, 2, "battlefield", ROCK)]
            t.step(["player:2", *preferred])
        else:
            t.step()
    else:
        raise AssertionError(("no real visit/crank trigger", name, cranked))
    before = t.view["players"]
    if name == "Tunnel of Love":
        t.reach(lambda: any("放逐所选生物" in text for text in t.options.values()), limit=140)
        blink, = [k for k, text in t.options.items() if "放逐所选生物" in text]
        fight, = [k for k, text in t.options.items() if "互斗" in text]
        proof["fight"] = physical.endswith("b")
        t.choose(fight if proof["fight"] else blink)
    t.reach(lambda: quiet(t), limit=140)
    assert t.view["turn"] == proof["trigger"][0]
    effect(t, physical, before, proof)
    if name == "Gallery of Legends" or (name == "Tunnel of Love" and not proof["fight"]):
        t.reach(lambda: t.view["turn"] > proof["trigger"][0], limit=300)
        for view in t.views:
            a,b = view["players"][:2]
            if name == "Gallery of Legends":
                assert all(c["id"] != proof["copy"] for c in a["battlefield"])
            else:
                assert all(p["exileCount"] == old["exileCount"] for p,old in zip((a,b),before))
                assert any(c["name"] == ROCK for c in b["battlefield"])


def effect(t, physical, before, proof):
    row = INDEX[physical]
    name, kind = row["name"], row["kind"]
    driver = DRIVER[kind][0]
    checked = True
    for view in t.views:
        a,b = view["players"][:2]
        bodies = [c for c in a["battlefield"] if c["name"] == driver]
        if name in {"Kiddie Coaster","Roller Coaster","Arms Depot","Inflation Station",
                    "Mandatory Friendship Shackles","Buzz Buggy","Quick-Stick Lick Trick","Tread Mill",
                    "Goblin Slingshot", "Applied Aeronautics", "Foam Weapons Kiosk"}:
            dp, dt = {"Kiddie Coaster":(1,0), "Roller Coaster":(2,0), "Arms Depot":(2,2),
                      "Inflation Station":(3,3), "Mandatory Friendship Shackles":(-1,-1),
                      "Buzz Buggy":(2,0), "Quick-Stick Lick Trick":(1,1), "Tread Mill":(1,2),
                      "Goblin Slingshot":(2,0), "Applied Aeronautics":(1,0),
                      "Foam Weapons Kiosk":(1,1)}[name]
            old, = [c for c in before[0]["battlefield"] if c["name"] == driver]
            assert (bodies[0]["power"], bodies[0]["toughness"]) == (old["power"]+dp,old["toughness"]+dt)
        elif name in {"Drop Tower", "Merry-Go-Round", "Turbo-Thwacking Auto-Hammer"}:
            kw = {"Drop Tower":"FLYING", "Merry-Go-Round":"HORSEMANSHIP",
                  "Turbo-Thwacking Auto-Hammer":"DOUBLESTRIKE"}[name]
            assert kw in {k.replace("_","") for k in bodies[0]["keywords"]}
        elif name in {"Clown Extruder","Concession Stand","Balloon Stand","Faerie Aerie",
                      "Dispatch Dispensary","Gnomeball Machine","Rapid Prototyper"}:
            sub, count = {"Clown Extruder":("Clown",1), "Concession Stand":("Food",1),
                          "Balloon Stand":("Balloon",1), "Faerie Aerie":("Spy",2),
                          "Dispatch Dispensary":("Rogue",1), "Gnomeball Machine":("Gnome",2),
                          "Rapid Prototyper":("Construct",1)}[name]
            assert sum(sub in c["currentType"].split() and c.get("tokenSourcePrintingKey")==physical
                       for c in a["battlefield"]) == count
        elif name == "Information Booth":
            assert before[0]["libraryCount"] == a["libraryCount"]+1 and a["handCount"] == before[0]["handCount"]+1
        elif name == "Division Table":
            assert b["life"] == before[1]["life"] - 2
        elif name == "Spinny Ride":
            assert any(c["tapped"] and c["name"] == ROCK for c in b["battlefield"])
        elif name == "Bounce Chamber":
            assert b["handCount"] == before[1]["handCount"] + 1 and not b["battlefield"]
        elif name == "Sundering Fork":
            assert b["graveyard"] == before[1]["graveyard"] + [ROCK]
        elif name == "Gallery of Legends":
            copy, = [c for c in a["battlefield"] if c.get("tokenSourcePrintingKey") == physical]
            assert copy["token"] and copy["copy"] and "HASTE" in copy["keywords"]
            assert copy["currentArtPrintingKey"] == copy["printingKey"] != physical
            assert a["exileCount"] > before[0]["exileCount"]
            proof["copy"] = copy["id"]
        elif name == "Tunnel of Love":
            if proof["fight"]:
                assert b["graveyard"].count(ROCK) > before[1]["graveyard"].count(ROCK)
            else:
                assert all(p["exileCount"] == old["exileCount"] + 1 for p,old in zip((a,b),before))
        elif name == "Storybook Ride":
            assert a["exileCount"] == before[0]["exileCount"] + 1
        elif name == "Trash Bin":
            assert a["libraryCount"] == before[0]["libraryCount"] - 2
            assert a["handCount"] == before[0]["handCount"] + 1
        elif name in {"Haunted House", "Refibrillator", "Lackey Recycler"}:
            assert a["graveyard"].count("Street Wraith") + 1 == before[0]["graveyard"].count("Street Wraith")
        elif name == "Sap Sucker":
            assert a["manaPool"][4] == before[0]["manaPool"][4] + 1
        else:
            checked = False
    if checked:
        proof["result"] = name


def check(physical, proof, four=False, kind=None):
    kind = INDEX[physical]["kind"] if physical else kind
    cfg = register(kind, physical, four)
    with launch(cfg, proof) as t:
        prepare(t, kind, INDEX[physical]["name"] if physical else "")
        obj = open_card(t,kind,cfg,physical,proof)
        if physical:
            visit(t,obj,proof)
        else:
            assert kind in obj["currentType"]


def work_a_double(proof):
    spell = "Work a Double"
    pool = basics("Contraption")
    own = cards({spell: 20, "Mountain": 40})
    own["contraptions"] = entries(pool)
    with launch(config([own, cards({"Island": 60})]), proof) as t:
        t.reach(lambda: main(t))
        for _ in range(20):
            if have(t, 1, "hand", "Mountain"):
                t.play(KEYS["Mountain"])
                t.reach(lambda: main(t))
            if any(key(c) in t.options for c in have(t, 1, "hand", spell)):
                cast(t, spell)
                break
            turn = t.view["turn"]
            t.reach(lambda: t.view["turn"] > turn and main(t))
        else:
            raise AssertionError("Work a Double never became castable")
        before = t.views
        for i in (0, 2):
            t.reach(lambda: "choice:2" in t.options and "曲柄槽" in t.options["choice:0"])
            assert t.seat == 1 and t.options[f"choice:{i}"] == f"曲柄槽 {i + 1}"
            t.choose(f"choice:{i}")
        t.reach(lambda: main(t))
        for v in t.views:
            p, opponent = v["players"]
            assert p["graveyard"].count(spell) == 1
            gears = [c for c in p["battlefield"] if "Contraption" in c["currentType"]]
            assert len(gears) == len({c["printingKey"] for c in gears}) == 2
            assert {c["sprocket"] for c in gears} == {1, 3}
            assert all(c["printingKey"] in pool and c["ownerSeat"] == 1 for c in gears)
        proof["assembled"] = [(c["printingKey"],c["sprocket"],c["currentRules"]) for c in gears]
        assert all(v["players"][0]["contraptionDeckCount"] == 15 for v in before)
        assert all(v["players"][0]["contraptionDeckCount"] == 13 and
                   not v["players"][1]["contraptionDeckCount"] for v in t.views)
        for physical, _, _ in proof["assembled"]:
            same(t,"battlefield",1,physical)


def bad_start(case, proof):
    kind, problem = case.split(":")
    first = basics(kind)
    opposite = "Attraction" if kind == "Contraption" else "Contraption"
    bad = cards({"Forest":60})
    expected = "辅助牌库张数不符"
    if problem == "short":
        bad[FIELD[kind]] = entries(first[:-1])
    elif problem == "duplicate":
        bad[FIELD[kind]] = entries(first + [INDEX[first[0]]["printings"][-1]])
        expected = "构筑辅助牌库不能包含同名牌"
    elif problem == "wrong-zone":
        bad[FIELD[kind]] = entries(first[:-1] + [basics(opposite)[0]])
        expected = "不属于所选区域"
    elif problem == "too-many":
        bad[FIELD[kind]] = deck({first[0]:501})["cards"]
    elif problem == "zero":
        bad[FIELD[kind]] = deck({first[0]:0})["cards"]
    elif problem == "main":
        bad["cards"] += entries(first[:1])
        expected = "尚未接入"
    else:
        raise ValueError(case)
    with launch(config([bad,cards({"Island":60})]), proof, invalid=expected):
        pass

