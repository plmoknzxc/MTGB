"""Traverse every printed dungeon room through real SA choices and per-seat views."""
from commander_smoke import key
from land_smoke import KEYS
from visible_state_smoke import field, game, main, one, ready

MINE = "Lost Mine of Phandelver"
MAGE = "Dungeon of the Mad Mage"
TOMB = "Tomb of Annihilation"
CITY = "Undercity"
PRINTS = {MINE: "TAFR/21", MAGE: "TAFR/20", TOMB: "TAFR/22", CITY: "TCLB/20"}
GARGOYLE = "Cloister Gargoyle"
SNOW = "Snow-Covered Plains"
PLUME = "White Plume Adventurer"


def check_face(card, name):
    assert card["zone"] == "Command" and card["name"] == card["helperArtName"] == name
    assert card["printingKey"] == PRINTS[name] and card["markerKind"] == "dungeon"
    assert card["ownerSeat"] == card["controllerSeat"] == 1 and card["id"] > 0
    assert card["effectMarker"] and card["currentRules"] == card["originalRules"]
    assert card["currentRules"].count(" — ") == {MINE: 7, MAGE: 9, TOMB: 5, CITY: 9}[name]


def check_room(t, name, room, last=False):
    for view in t.views:
        me = view["players"][0]
        for opp in view["players"][1:]:
            assert not opp.get("completedDungeons") and not opp.get("effectMarkers")
        markers = [m for m in me["effectMarkers"] if m.get("markerKind") == "dungeon"]
        if last:
            assert not markers and me["completedDungeons"] == [name]
        else:
            marker, = markers
            check_face(marker, name)
            assert marker["dungeonRoom"] == room
            assert room + " — " in marker["currentRules"]


def choose_route(t, route):
    req = t.request
    if req.get("selectionPurpose") == "dungeon":
        assert req["kind"] == "InputSelectCardsFromList"
        expected = [MINE, MAGE, TOMB]  # Undercity is never offered on an ordinary venture.
        assert [o["card"]["name"] for o in req["options"]] == expected
        for o in req["options"]:
            check_face(o["card"], o["card"]["name"])
        assert len({o["card"]["id"] for o in req["options"]}) == 3
        dungeon = route.pop(0)
        return next(o["id"] for o in req["options"] if o["card"]["name"] == dungeon)
    if req.get("selectionPurpose") == "dungeonRoom":
        marker = req["sourceCard"]
        check_face(marker, marker["name"])
        assert req["kind"] == "dialog" and req["sourceCardId"] == marker["id"]
        assert all(lbl in marker["currentRules"].splitlines() for lbl in t.options.values())
        next_room = route.pop(0)
        return next(k for k, lbl in t.options.items() if lbl.startswith(next_room + " — "))
    return None


def answer(t, route, play=0):
    move = choose_route(t, route)
    if move is not None:
        return move
    req = t.request
    opts = t.options
    if req["kind"] == "RevealCards":
        assert t.seat != 1 and not t.views[t.seat - 1]["players"][0]["hand"]
        shown = req["previewCards"]
        if "死亡三神王座" in req["message"]:
            assert len(shown) == 10 and all(c["zone"] == "Library" for c in shown)
        elif "疯狂法师巢穴" in req["message"]:
            assert len(shown) == 3 and all(c["zone"] == "Hand" for c in shown)
            assert {key(c) for c in shown} <= {key(c) for c in t.player(1)["hand"]}
        else:
            assert "搜寻" in req["message"] and len(shown) == 1 and shown[0]["name"] == SNOW
        assert len({c["id"] for c in shown}) == len(shown)
        return "confirm-cards"
    if req["kind"] == "InputSelectTargets":
        return next(k for k in opts if k == "player:2" or k.startswith("card:"))
    if req["kind"] == "InputSelectCardsFromList":
        unpicked = {o["id"]: o["label"] for o in req["options"]
                    if o["id"].startswith("card:") and not o.get("selected")}
        if "符文石洞窟" in req["message"]:
            assert req["maxCount"] == 2 and "confirm-cards" in opts, (opts, req.get("maxCount"))
            return next(iter(unpicked)) if req["selectedCount"] < play else "confirm-cards"
        if "疯狂法师巢穴" in req["message"] and play:
            assert req["maxCount"] == 1
            if req["selectedCount"] == 0:
                return next(k for k, label in unpicked.items() if label == "庞巨血口龙")
        if req.get("selectionPurpose") == "librarySearch" and req.get("selectedCount", 0) == 0:
            return next(iter(unpicked))
        if "confirm-cards" not in opts and "ok" not in opts:
            return next((k for k, lbl in unpicked.items() if "覆雪" in lbl), next(iter(unpicked)))
    if req["kind"] == "InputAttack" and "ok" not in opts:
        assert "attack-all" in opts
        return next(k for k in opts if k.startswith("attack:"))
    for k in ("ok", "confirm-scry", "confirm-cards", "choice:0", "yes", "no", "keep"):
        if k in opts:
            return k
    return next(k for k in opts if k.startswith(("scry-top:", "card:")))


def through(t, route, condition, play=0):
    shows = []
    for _ in range(550):
        if condition():
            return shows
        if t.request["kind"] == "RevealCards":
            shows.append(t.seat)
        t.choose(answer(t, route, play))
    raise AssertionError((t.view["turn"], t.request["kind"], t.options))


def venture(name, rooms, choices, seats=2, play=0):
    n = len(rooms)
    route = [name, *choices]
    pool = {"Plains": 3, GARGOYLE: n, SNOW: 57 - n}
    if "Runestone Caverns" in rooms:
        pool = {"Plains": 3, GARGOYLE: 7, SNOW: 4 if seats == 4 else 3, "Memnite": 2, "Mountain": 2, "Colossal Dreadmaw": 42 if seats == 4 else 43}
    with game(pool, seats) as t:
        for i in range(1, n + 3):
            main(t, i)
            if i <= 3:
                t.play(KEYS["Plains"])
            elif any(c["name"] == SNOW for c in t.player(1)["hand"]):
                t.play(KEYS[SNOW])
            if i < 3:
                continue
            t.play(KEYS[GARGOYLE])
            before = t.player(1)["libraryCount"]
            audience = through(t, route, lambda: ready(t), play)
            room = rooms[i - 3]
            check_room(t, name, room, i == n + 2)
            assert sorted(audience) == (list(range(2, seats + 1)) if room == "Mad Wizard's Lair" else []), (room, audience)
            board = field(t)
            if room == "Goblin Lair":
                assert one(board, "Goblin Token")["power"] == 1
            if room in ("Goblin Bazaar", "Mine Tunnels"):
                assert one(board, "Treasure Token")["token"]
            if room == "Dark Pool":
                assert t.player(1)["life"] == 41
                assert [t.player(s)["life"] for s in (2, 3, 4)] == [39, 39, 39]
            if room == "Storeroom":
                assert next(c for c in board if c["creature"])["power"] == 1
            if room == "Fungi Cavern":
                assert min(c["power"] for c in board if c["creature"]) == -4
            if room == "Temple of Dumathoin":
                assert before - t.player(1)["libraryCount"] == 1
            if room == "Yawning Portal":
                assert t.player(1)["life"] == (41 if t.seats == 4 else 21)
            if room == "Muiral's Graveyard":
                assert len([c for c in board if c["name"] == "Skeleton Token" and c["power"] == 1]) == 2
            if room == "Runestone Caverns":
                assert sum(c["name"] == "Memnite" for c in board) == play, (seats, play, [c["name"] for c in board], [c["name"] for c in t.player(1)["exileCards"]])
                left = t.player(1)["exileCards"]
                assert len(left) == 2 - play and all(key(c) not in t.options for c in left)
            if room == "Mad Wizard's Lair":
                assert before - t.player(1)["libraryCount"] == 3
                if "Runestone Caverns" in rooms:
                    assert sum(c["name"] == "Colossal Dreadmaw" for c in board) == int(bool(play))
                    assert sum(c["name"] == "Colossal Dreadmaw" for c in t.player(1)["hand"]) == 3 - int(bool(play))
            if room == "Trapped Entry":
                assert [t.player(s)["life"] for s in (1, 2)] == [19, 19]
            if room == "Sandfall Cell":
                assert [t.player(s)["life"] for s in (1, 2)] == [19, 17]
            if room == "Oubliette":
                assert not any(c["creature"] for c in board)  # Two different artifact creatures sacrificed.
                assert sum(c["land"] for c in board) == 3
            if room == "Cradle of the Death God":
                god = one(board, "The Atropal")
                assert god["power"] == god["toughness"] == 4 and "DEATHTOUCH" in god["keywords"]
        assert not route
        guards = [c for c in field(t) if c["name"] == GARGOYLE]
        assert guards and all("FLYING" in c["keywords"] and c["power"] >= 3 for c in guards)


def initiative(path, choices, creature, seats=2):
    route = list(choices)
    pool = {"Plains": 3, PLUME: 1, GARGOYLE: 4, SNOW: 52}
    if creature:
        pool.update({SNOW: 1, "Memnite": 51})
    with game(pool, seats) as t:
        for i in range(1, 4):
            main(t, i)
            t.play(KEYS["Plains"])
        t.play(KEYS[PLUME])
        for i, room in enumerate(path, 3):
            audience = through(t, route, lambda: ready(t) and t.view["turn"] == (i - 1) * seats + 1 and t.view["phase"] == "MAIN1")
            assert sorted(audience) == (list(range(2, seats + 1)) if i == 7 or (i == 3 and not creature) else []), (room, audience)
            check_room(t, CITY, room, i == 7)
            if room == "Forge":
                assert one(field(t), PLUME)["power"] == 5
            if room == "Trap!":
                assert t.player(2)["life"] == (35 if seats == 4 else 15)
            if room == "Stash":
                assert one(field(t), "Treasure Token")["token"]
            if room == "Catacombs":
                skeleton = one(field(t), "Skeleton Token")
                assert (skeleton["power"], skeleton["toughness"]) == (4, 1)
                assert "MENACE" in skeleton["keywords"]
        assert not route
        if "Arena" in path:
            assert t.player(2)["life"] == 17  # Required goaded attack.
        if creature:
            body = one(field(t), "Memnite")
            assert body["power"] == 4 and "HEXPROOF" in body["keywords"]
            through(t, route, lambda: ready(t) and t.view["turn"] == 7 * seats + 1 and t.view["phase"] == "MAIN1")
            body = one(field(t), "Memnite")
            assert body["power"] == 4 and "HEXPROOF" not in body["keywords"]
            check_room(t, CITY, "Secret Entrance")
            assert t.player(1)["completedDungeons"] == [CITY]
        else:
            assert not any(c["name"] == "Memnite" for c in field(t))


def cavern(first, second="Memnite", *, seats=2, accept=("yes", "yes"), keep_land=True,
           face=0, modes=0, x=0, targets=1, retarget=False):
    """Real venture through Goblin Bazaar. Two cards occupy the next two library slots."""
    route = [MAGE, "Goblin Bazaar", "Runestone Caverns"]
    pool = {"Plains": 3, GARGOYLE: 7, SNOW: 4 if seats == 4 else 3}
    for name in (first, second):
        pool[name] = pool.get(name, 0) + 1
    pool["Forest"] = 60 - sum(pool.values())
    with game(pool, seats) as t:
        for i in range(1, 8):
            main(t, i)
            if i <= 3:
                t.play(KEYS["Plains"])
            elif (i != 7 or keep_land) and any(c["name"] == SNOW for c in t.player(1)["hand"]):
                t.play(KEYS[SNOW])
            if 3 <= i <= 6:
                t.play(KEYS[GARGOYLE])
                through(t, route, lambda: ready(t))
        t.play(KEYS[GARGOYLE])
        costs, faces, groups, amounts, targeted = [], [], [], [], []
        before = t.player(1)
        retry = retarget
        target_history = []
        for _ in range(90):
            if ready(t):
                break
            req, opts = t.request, t.options
            kind = req["kind"]
            msg = req.get("message", "")
            if kind == "InputConfirm" and "yes" in opts:
                assert "支付" in msg and ("施放" in msg or "增幅" in msg) and "no" in opts
                move = accept[len(costs)]
                costs.append(msg)
            elif kind == "InputSelectTargets":
                source = req["sourceCard"]
                targeted.append(source["name"])
                assert source["zone"] == "Exile" and source["id"] == req["sourceCardId"]
                selected = [o["id"] for o in req["options"] if o.get("selected")]
                if req["maxCount"] > 1:
                    assert len(selected) == req["selectedCount"]
                    assert req["remainingCount"] == max(0, req["minCount"] - len(selected))
                    target_history.append(len(selected))
                    if retry and selected:
                        retry = False
                        move = selected[0]
                    elif len(selected) >= targets:
                        move = "ok"
                    else:
                        move = next(k for k in ("player:2", "player:1", *opts)
                                    if k in opts and k not in selected and k != "ok")
                else:
                    move = "player:2" if "player:2" in opts else next(k for k in opts if k.startswith("card:"))
            elif kind == "dialog" and not req.get("selectionPurpose"):
                if "牌面" in msg:
                    faces.append(list(opts.values()))
                    move = f"choice:{face}"
                elif "施放模式" in msg:
                    groups.append(list(opts.values()))
                    move = f"choice:{modes}"
                else:
                    assert "X" in msg
                    amounts.append(opts[f"choice:{x}"])
                    move = f"choice:{x}"
            elif kind == "InputSelectCardsFromList" and "符文石洞窟" in msg:
                free = [o["id"] for o in req["options"] if o["id"].startswith("card:") and not o.get("selected")]
                move = free[0] if free and req.get("selectedCount", 0) < 2 else "confirm-cards"
            elif kind == "AssignAmount":
                move = "confirm-amount"
            else:
                move = answer(t, route)
            t.choose(move)
        assert ready(t) and not route and not retry
        check_room(t, MAGE, "Runestone Caverns")
        me = t.player(1)
        board = field(t)
        exiled = [c["name"] for c in me["exileCards"]]
        assert all(key(c) not in t.options for c in me["exileCards"] if c["name"] != "Bonecrusher Giant")
        return dict(costs=costs, faces=faces, groups=groups, amounts=amounts, targets=targeted,
                    history=target_history, exiled=exiled, tapped=sum(c["land"] and c["tapped"] for c in board),
                    field=[c["name"] for c in board], lands=sum(c["land"] for c in board),
                    bodies={c["name"]: c["power"] for c in board if c["creature"]},
                    opponent=t.player(2)["life"], life=me["life"], drawn=before["libraryCount"] - me["libraryCount"] - 2,
                    net=me["handCount"] - before["handCount"])


def paid_plays():
    lions = "Savannah Lions"
    both = cavern(lions, lions)
    assert both["costs"] == ["是否支付{W}施放「草原雄狮」？"] * 2
    assert both["field"].count(lions) == 2 and both["tapped"] == 5 and not both["exiled"]
    one_only = cavern(lions, lions, seats=4, accept=("no", "yes"))
    assert one_only["costs"] == both["costs"] and one_only["field"].count(lions) == 1
    assert one_only["tapped"] == 4 and one_only["exiled"] == [lions]
    big = "Colossal Dreadmaw"
    short = cavern(big, big)
    assert not short["costs"] and short["exiled"] == [big, big] and short["tapped"] == 3
    shock = cavern("Shock")
    assert shock["opponent"] == 18 and "Treasure Token" not in shock["field"]
    assert "Memnite" in shock["field"] and shock["targets"] == ["Shock"]
    removal = cavern("Swords to Plowshares")
    assert removal["exiled"] == [GARGOYLE] and removal["field"].count(GARGOYLE) == 4
    for x in (1, 2):
        ballista = cavern("Walking Ballista", seats=4, x=x)
        assert ballista["amounts"] == [f"X = {x}"] and ballista["bodies"]["Walking Ballista"] == x
        assert ballista["tapped"] == 3 + 2 * x
    for kick in (True, False):
        burst = cavern("Burst Lightning", seats=4, accept=("yes", "yes" if kick else "no"))
        assert burst["opponent"] == (36 if kick else 38) and burst["tapped"] == (7 if kick else 3)
        assert len(burst["costs"]) == 2 and "增幅{4}" in burst["costs"][1]
    discard = cavern("Thrill of Possibility")
    sacrifice = cavern("Village Rites", seats=4)
    assert discard["drawn"] == sacrifice["drawn"] == 2
    assert discard["net"] == 1 and sacrifice["net"] == 2 and sacrifice["field"].count(GARGOYLE) == 4
    for result in (discard, sacrifice):
        assert "额外费用" in result["costs"][0] and "Memnite" in result["field"]


def faces_and_modes():
    land = cavern("Mountain", "Mountain", keep_land=False)
    assert land["lands"] == 6 and land["field"].count("Mountain") == 1 and land["exiled"] == ["Mountain"]
    modal = "Bala Ged Recovery"
    back = cavern(modal, modal, face=1, seats=4, keep_land=False)
    assert back["faces"] == [["巴勒格复苏", "巴勒格圣所"]] and back["lands"] == 7
    assert back["field"].count("Bala Ged Sanctuary") == 1 and back["tapped"] == 4
    assert back["exiled"] == [modal] and not back["costs"]
    no_land = cavern(modal, seats=4)
    assert not no_land["faces"] and no_land["exiled"] == [modal] and no_land["lands"] == 7
    pathway = cavern("Riverglide Pathway", seats=4, keep_land=False, face=1)
    assert pathway["faces"] == [["河流通路", "熔流通路"]] and "Lavaglide Pathway" in pathway["field"]
    giant = "Bonecrusher Giant"
    front = cavern(giant)
    stomp = cavern(giant, face=1)
    assert front["faces"] == stomp["faces"] == [["碎骨巨人", "历险 · 一脚踩下"]]
    assert giant in front["field"] and not front["exiled"] and front["tapped"] == 5
    assert stomp["targets"] == ["Stomp"] and stomp["opponent"] == 18 and stomp["exiled"] == [giant]
    assert "一脚踩下" in stomp["costs"][0] and stomp["tapped"] == 4
    split = "Fire // Ice"
    single = cavern(split, seats=4)
    double = cavern(split, targets=2, retarget=True)
    ice = cavern(split, face=1)
    assert single["faces"] == double["faces"] == ice["faces"] == [["热火", "寒冰"]]
    assert single["opponent"] == 38 and single["life"] == 41 and single["history"] == [0, 1]
    assert double["history"] == [0, 1, 0, 1, 2] and set(double["targets"]) == {"Fire"}
    assert double["opponent"] == 19 and double["life"] == 20
    assert ice["targets"] == ["Ice"] and ice["drawn"] == 1 and "寒冰" in ice["costs"][0]
    charm = cavern("Boros Charm", seats=4)
    assert charm["opponent"] == 36 and len(charm["groups"][0]) == 3
    basic = cavern("Blessed Alliance")
    extra = cavern("Blessed Alliance", seats=4, modes=3, targets=0)
    refused = cavern("Blessed Alliance", seats=4, modes=6, targets=0)
    assert basic["groups"] == extra["groups"] == refused["groups"] and len(extra["groups"][0]) == 7
    assert basic["opponent"] == 24 and "{1}{W}" in basic["costs"][0]
    assert extra["opponent"] == 44 and "{3}{W}" in extra["costs"][0]
    assert not refused["costs"] and refused["opponent"] == 40 and refused["exiled"] == ["Blessed Alliance"]


def free_cast(first, damage, hand_count, *, extra="", faces=(), modes=0):
    # Leave the final land drop unused. The last room allows casting only,
    # so even with a land drop left its cards cannot be played as lands.
    route = [MAGE, "Goblin Bazaar", "Runestone Caverns"]
    pool = {"Plains": 3, GARGOYLE: 7, SNOW: 3, "Memnite": 2, "Mountain": 2, first: 43}
    with game(pool) as t:
        for i in range(1, 10):
            main(t, i)
            if i <= 3:
                t.play(KEYS["Plains"])
            elif i < 9 and any(c["name"] == SNOW for c in t.player(1)["hand"]):
                t.play(KEYS[SNOW])
            if i < 3:
                continue
            t.play(KEYS[GARGOYLE])
            if i < 9:
                through(t, route, lambda: ready(t))
        announced = []
        face_choices, mode_choices, paid, shown = (), 0, [], []
        for _ in range(80):
            if ready(t):
                break
            r = t.request
            msg, kind = r.get("message", ""), r["kind"]
            if kind == "RevealCards":
                shown.extend(c["name"] for c in r["previewCards"])
            if kind == "InputSelectCardsFromList" and "疯狂法师巢穴" in msg and not r["selectedCount"]:
                move = next(k for k in t.options if k.startswith("card:"))
            elif kind == "InputSelectTargets":
                announced.append(r["sourceCard"]["name"])
                assert r["sourceCard"]["zone"] == "Hand"
                move = "ok" if "ok" in t.options else answer(t, route)
            elif kind == "dialog" and "牌面" in msg:
                face_choices = tuple(t.options.values())
                move = "choice:1"
            elif kind == "dialog" and "施放模式" in msg:
                mode_choices = len(t.options)
                move = "choice:0"
            elif kind == "InputConfirm":
                assert "{0}" not in msg
                paid.append(msg)
                move = "yes"
            else:
                move = answer(t, route)
            t.choose(move)
        assert ready(t) and not route and shown == [first] * 3
        check_room(t, MAGE, "Mad Wizard's Lair", True)
        assert t.player(2)["life"] == 20 - damage and t.player(1)["handCount"] == hand_count
        assert face_choices == faces and mode_choices == modes
        if extra:
            assert len(paid) == 1 and extra in paid[0], (first, paid)
        else:
            assert not paid
        if first == "Bala Ged Recovery":
            assert "Bala Ged Sanctuary" not in {c["name"] for c in field(t)}
            assert not announced and len([c for c in t.player(1)["hand"] if c["name"] == first]) == 3
        if first == "Bonecrusher Giant":
            assert announced == ["Stomp"] and one(t.player(1)["exileCards"], first)
        if first == "Village Rites":
            assert sum(c["name"] == GARGOYLE for c in field(t)) == 6
        if first == "Fire // Ice":
            assert announced == ["Ice"]
        if first == "Colossal Dreadmaw":
            assert one(field(t), first)["power"] == 6


def free_plays():
    free_cast("Bala Ged Recovery", 0, 5)
    free_cast("Bonecrusher Giant", 2, 4, faces=("碎骨巨人", "历险 · 一脚踩下"))
    free_cast("Boros Charm", 4, 4, modes=3)
    free_cast("Blessed Alliance", -4, 4, modes=7)
    free_cast("Fire // Ice", 0, 5, faces=("热火", "寒冰"))
    free_cast("Village Rites", 0, 6, extra="牺牲一个生物")
    free_cast("Thrill of Possibility", 0, 5, extra="弃一张牌")
    free_cast("Burst Lightning", 4, 4, extra="增幅{4}")
    free_cast("Colossal Dreadmaw", 0, 4)


def run():
    paid_plays()
    faces_and_modes()
    free_plays()
    for a, b, seats in [("Goblin Lair", "Storeroom", 2), ("Goblin Lair", "Dark Pool", 4),
                        ("Mine Tunnels", "Fungi Cavern", 2)]:
        venture(MINE, ["Cave Entrance", a, b, "Temple of Dumathoin"], [a, b], seats)
    for a, b, count in [("Goblin Bazaar", "Runestone Caverns", 2), ("Goblin Bazaar", "Runestone Caverns", 0),
                        ("Twisted Caverns", "Muiral's Graveyard", 0)]:
        venture(MAGE, ["Yawning Portal", "Dungeon Level", a, "Lost Level", b, "Deep Mines", "Mad Wizard's Lair"],
                [a, b], seats=4 if count == 2 else 2, play=count)
    venture(TOMB, ["Trapped Entry", "Veils of Fear", "Sandfall Cell", "Cradle of the Death God"], ["Veils of Fear"])
    venture(TOMB, ["Trapped Entry", "Oubliette", "Cradle of the Death God"], ["Oubliette"])
    for a, b, c, found in [("Forge", "Trap!", "Archives", True), ("Lost Well", "Arena", "Catacombs", True),
                            ("Lost Well", "Stash", "Catacombs", False)]:
        choices = [a, b, c] if b == "Arena" else [a, b]
        initiative(["Secret Entrance", a, b, c, "Throne of the Dead Three"], choices, found, seats=4 if b == 'Trap!' else 2)


if __name__ == "__main__":
    run()
    print("PASS dungeon maps, branches, costs, initiative, completion and four-seat visibility")
