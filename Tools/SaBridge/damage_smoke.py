"""Resolve damage based on the controller's board, through both SA seats."""
from land_smoke import KEYS, table
from static_smoke import main, permanent

BLAST = "Galvanic Blast"
STRIKE = "Seismic Strike"
RAID = "Massive Raid"
FANATIC = "Mogg Fanatic"
CRYPT = "Tormod's Crypt"
WALL = "Steel Wall"
OPPONENT = {"Mountain": 30, WALL: 30}


def key(card):
    return "card:" + str(card["id"])


def opponent_board(t):
    # Include a Mountain and an artifact creature on the *other* side of the board.
    other = 3 - t.first
    for name in ("Mountain", WALL):
        t.forward(lambda: t.seat == other and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
        hand = t.frame["views"][other-1]["players"][other-1]["hand"]
        t.choose(key(next(c for c in hand if c["name"] == name)))
    main(t, 3)
    assert permanent(t.opp, WALL)["toughness"] == 4


def cast(t, spell, target, allowed, keyword):
    before = t.view["players"]
    card = t.use("hand", spell)
    # Script variable X is calculated by SA, never paid or selected here.
    pick = t.request
    assert pick["kind"] == "InputSelectTargets" and pick["sourceCard"] == card
    assert set(t.options) == allowed | {"cancel"}, t.options
    text = pick["abilityText"]
    assert keyword in text and "伤害" in text and text == pick["message"], text
    t.choose(key(permanent(t.own, "Mountain")), reject=True)
    t.choose("cancel")
    assert not t.view["stackItems"] and before == t.view["players"]
    assert t.use("hand", spell) == card
    t.choose(target, reject=True, stale=pick["requestId"])
    t.choose(target)
    for view in t.frame["views"]:
        item, = view["stackItems"]
        assert item["kind"] == "spell" and item["controllerSeat"] == t.first
        assert item["source"]["printingKey"] == KEYS[spell] and not item["hasXValue"]
        assert item["description"] == text
        arrow, = item["targets"]
        assert arrow["kind"] + ":" + str(arrow["id"]) == target
        if arrow["kind"] == "card":
            assert arrow["card"] == permanent(t.opp, WALL)
        else:
            assert arrow["playerSeat"] == 3 - t.first


def blast(first, count, sacrifice, creature):
    with table({CRYPT: 29, "Mountain": 11, BLAST: 20}, first, opponent=OPPONENT) as t:
        t.use("hand", "Mountain")
        for _ in range(count):
            t.use("hand", CRYPT)
            main(t, 1)
        opponent_board(t)
        wall = key(permanent(t.opp, WALL))
        player = f"player:{3-first}"
        cast(t, BLAST, wall if creature else player, {wall, "player:1", "player:2"}, "神器")
        assert permanent(t.own, "Mountain")["tapped"]
        if sacrifice:
            t.use("battlefield", CRYPT)
            t.choose(player)
            assert [s["source"]["name"] for s in t.view["stackItems"]] == [CRYPT, BLAST]
            t.forward(lambda: t.view["stackCount"] == 1)
            assert t.own["graveyard"] == [CRYPT]
            assert t.opp["life"] == 20 and permanent(t.opp, WALL)["damage"] == 0
        main(t, 3)
        remaining = count - int(sacrifice)
        assert sum(c["name"] == CRYPT for c in t.own["battlefield"]) == remaining
        assert BLAST in t.own["graveyard"]
        damage = 4 if remaining >= 3 else 2
        assert t.opp["life"] == (20 if creature else 20 - damage)
        if creature and damage == 4:
            assert t.opp["graveyard"] == [WALL]
        else:
            assert permanent(t.opp, WALL)["damage"] == (damage if creature else 0)


def seismic(first):
    with table({"Taiga": 15, "Mountain": 14, "Island": 11, STRIKE: 20},
               first, opponent=OPPONENT) as t:
        t.use("hand", "Mountain")
        opponent_board(t)
        t.use("hand", "Taiga")
        main(t, 5)
        t.use("hand", "Island")
        wall = key(permanent(t.opp, WALL))
        cast(t, STRIKE, wall, {wall}, "山脉")
        main(t, 5)
        # Taiga has the Mountain subtype. The opposing Mountain doesn't count.
        assert permanent(t.opp, WALL)["damage"] == 2 and t.own["graveyard"] == [STRIKE]


def raid(first, sacrificed):
    # Seed 819. Both seats can cast exactly two Fanatics before turn five.
    lands = 29 if first == 1 else 24
    with table({"Mountain": lands, FANATIC: 40 - lands, RAID: 20}, first, opponent=OPPONENT) as t:
        t.use("hand", "Mountain")
        t.use("hand", FANATIC)
        main(t, 1)
        opponent_board(t)
        t.use("hand", "Mountain")
        t.use("hand", FANATIC)
        main(t, 5)
        t.use("hand", "Mountain")
        wall = key(permanent(t.opp, WALL))
        allowed = {wall, "player:1", "player:2"}
        allowed.update(key(c) for c in t.own["battlefield"] if c["name"] == FANATIC)
        cast(t, RAID, wall, allowed, "生物")
        for _ in range(sacrificed):
            t.use("battlefield", FANATIC)
            t.choose(f"player:{3-first}")
        assert t.view["stackCount"] == 1 + sacrificed
        main(t, 5)
        assert RAID in t.own["graveyard"] and t.own["graveyard"].count(FANATIC) == sacrificed
        assert t.opp["life"] == 20 - sacrificed
        assert permanent(t.opp, WALL)["damage"] == 2 - sacrificed


if __name__ == "__main__":
    for seat in (1, 2):
        for wall_target in (True, False):
            for artifacts, respond in ((2, False), (3, False), (3, True)):
                blast(seat, artifacts, respond, wall_target)
        seismic(seat)
        for count in (0, 1, 2):
            raid(seat, count)
        print("PASS metalcraft, mountain types, creature counts, responses and target arrows", seat)
