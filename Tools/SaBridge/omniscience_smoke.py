"""Omniscience Draft, using the real authority protocol and both private projections."""
from conspiracy_smoke import KEYS, Table, deck, game

FORMAT = "omniscience-draft"
EMBLEM = "全知全能徽记"
ZERO = [0] * 6
FIVE = [1] * 5 + [0]


def copies(name):
    return deck({KEYS[name]: 40})


def key(card):
    return "card:" + str(card["id"])


def emblem(t, seat=1):
    return key(next(e for e in t.view["players"][seat-1]["emblems"] if e["name"] == EMBLEM))


def advance(t, seat=1, phase="MAIN1"):
    for _ in range(100):
        if t.seat == seat and t.view["phase"] == phase and t.request["kind"] == "InputPassPriority":
            return
        t.choose("keep" if "keep" in t.options else "ok")
    raise AssertionError(t.request)


def mana():
    with game(FORMAT, [copies("Darksteel Colossus"), copies("Island")]) as proc:
        t = Table(proc, 1)
        for view in t.frame["views"]:
            assert view["formatId"] == FORMAT
            for p in view["players"]:
                assert len(p["emblems"]) == 1 and p["emblems"][0]["emblem"]
                assert p["emblems"][0]["ownerSeat"] == p["seat"]
                assert not p["commandCards"] and p["handCount"] == 3
        advance(t, phase="UPKEEP")
        a, b = emblem(t), emblem(t, 2)
        assert a != b and b not in t.options
        assert not any(key(c) in t.options for c in t.own["hand"])
        t.choose(a)
        assert t.own["manaPool"] == FIVE and a not in t.options
        t.choose("undo-mana")
        assert t.own["manaPool"] == ZERO and a in t.options
        t.choose(a)
        t.choose("ok")
        assert t.seat == 2 and a not in t.options
        t.choose(b)
        assert t.opp["manaPool"] == FIVE and b not in t.options
        advance(t)
        assert a not in t.options and t.own["manaPool"] == ZERO
        t.choose(key(t.own["hand"][0]))
        for _ in range(10):
            if t.own["battlefield"]:
                break
            t.choose("ok")
        assert t.own["battlefield"][0]["name"] == "Darksteel Colossus"
        assert len(t.own["hand"]) == 2
        advance(t, 2, "UPKEEP")
        assert b in t.options
        t.choose("ok")
        assert t.seat == 1 and a in t.options

def opening():
    with game(FORMAT, [copies("Island")] * 2) as proc:
        t = Table(proc, 1)
        t.choose("again")
        if t.seat == 2:
            t.choose("keep")
        assert t.seat == 1 and len(t.own["hand"]) == 3
        t.choose("keep")
        assert t.request["kind"] == "InputLondonMulligan" and t.request["remainingCount"] == 1
        t.choose(key(t.own["hand"][0]))
        t.choose("ok")
        advance(t)
        assert len(t.own["hand"]) == 2 and t.own["libraryCount"] == 38
        t.choose(key(t.own["hand"][0]))
        assert len(t.own["battlefield"]) == 1 and key(t.own["hand"][0]) not in t.options
    with game("draft", [copies("Darksteel Colossus")] * 2) as proc:
        t = Table(proc, 1)
        advance(t)
        assert not t.own["emblems"] and len(t.own["hand"]) == 7
        assert not any(key(c) in t.options for c in t.own["hand"])


def resolve(t):
    for _ in range(18):
        assert t.request["kind"] == "InputPassPriority", t.request
        if t.seat == 1 and not t.view["stackCount"]:
            return
        t.choose("ok")
    raise AssertionError(t.request)


def fees():
    for name, method in [("Thraben Inspector", "免费"), ("Jayemdae Tome", "免费"),
                         ("Kavu Titan", "增幅"), ("Kavu Titan", "免费"),
                         ("Bender's Waterskin", "施放"), ("Bender's Waterskin", "免费"),
                         ("Fireball", "免费"), ("Lightning Bolt", "免费")]:
        with game(FORMAT, [copies(name), copies("Island")]) as proc:
            t = Table(proc, 1)
            advance(t)
            h = key(t.own["hand"][0])
            t.choose(h)
            assert t.request["kind"] == "dialog" and t.request["sourceCardId"] == int(h[5:])
            t.choose("cancel")
            assert emblem(t) in t.options and t.own["manaPool"] == ZERO
            t.choose(h)
            labels = {"免费": "全知全能徽记 · 不支付法术力费用", "施放": "施放",
                      "增幅": "全知全能徽记 · 增幅 · 额外支付 {2}{G}"}
            opt, = [o for o in t.request["options"] if o["label"] == labels[method]]
            if method != "施放":
                assert opt["faceKind"] == "alternative"
            t.choose(opt["id"])
            if name in ("Lightning Bolt", "Fireball"):
                assert t.request["kind"] == "InputSelectTargets", t.request
                t.choose("player:2")
                t.choose("ok")
            resolve(t)
            if method == "免费":
                assert t.own["manaPool"] == ZERO and emblem(t) in t.options
            else:
                assert sum(t.own["manaPool"]) == 2 and emblem(t) not in t.options
            if name == "Kavu Titan":
                assert t.own["battlefield"][0]["power"] == (5 if method == "增幅" else 2)
            elif name in ("Lightning Bolt", "Fireball"):
                assert t.opp["life"] == (17 if name == "Lightning Bolt" else 20)
            elif name in ("Thraben Inspector", "Jayemdae Tome"):
                clue = name == "Thraben Inspector"
                source = t.own["battlefield"][-1]
                assert source["name"] == ("Clue Token" if clue else name)
                t.choose(key(source))
                resolve(t)
                assert len(t.own["hand"]) == 3 and len(t.own["battlefield"]) == 1
                assert sum(t.own["manaPool"]) == (3 if clue else 1)
                assert emblem(t) not in t.options and "undo-mana" not in t.options
            else:
                assert t.own["battlefield"][0]["name"] == name


def mixed_hand():
    cases = [
        ("Behold the Multiverse", "预示", 2, 3),
        ("Demon Bolt", "预示", 2, 3),
        ("Boon of the Wish-Giver", "循环", 3, 4),
        ("Boon of the Wish-Giver", EMBLEM, 6, 0),
        ("Shark Typhoon", "X = 2", 3, 1),
    ]
    for name, pick, hand, mana_left in cases:
        with game(FORMAT, [copies(name), copies("Island")]) as proc:
            t = Table(proc, 1)
            advance(t)
            t.choose(key(t.own["hand"][0]))
            assert t.request["kind"] == "dialog"
            labels = list(t.options.values())
            assert len(set(labels)) == len(labels) and "替代费用：。" not in labels
            assert any(EMBLEM in v for v in labels) == (name != "Demon Bolt")
            [choice] = [k for k, v in t.options.items() if pick in v]
            t.choose(choice)
            resolve(t)
            assert len(t.own["hand"]) == hand and sum(t.own["manaPool"]) == mana_left
            assert (emblem(t) in t.options) == (pick == EMBLEM)
            if pick == "预示":
                [card] = t.own["exileCards"]
                assert card["faceDown"] and card["name"] == name
                [hidden] = t.frame["views"][1]["players"][0]["exileCards"]
                assert hidden["faceDown"] and hidden["name"] == "面朝下的牌"
            if name == "Shark Typhoon":
                [token] = t.own["battlefield"]
                assert token["name"] == "Shark Token" and token["power"] == token["toughness"] == 2


def opponent():
    from smoke import duel
    def choose(req, view):
        return "keep" if req["kind"] == "InputMulligan" else "ok"
    facts, (turn, winner) = duel(819, 2, decks=[copies("Island"), copies("Darksteel Colossus")],
                                format_id=FORMAT, choose=choose)
    assert "damage" in facts and winner == 2 and turn < 10, (facts, turn, winner)


if __name__ == "__main__":
    opening()
    mana()
    fees()
    mixed_hand()
    opponent()
    print("PASS omniscience-draft")
