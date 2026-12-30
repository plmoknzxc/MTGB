"""Drive real SA choices and compare MTGB public fields from every seat."""
from commander_smoke import key
from land_smoke import KEYS
from review_smoke import deck, table


def game(pool, seats=2, **settings):
    decks = [deck({KEYS["Island"]: 60})] * seats
    decks[0] = deck({KEYS[name]: count for name, count in pool.items()})
    return table(decks, formatId="commander" if seats > 2 else "none",
                 startingLife=40 if seats > 2 else 20,
                 options=dict(skipDeckCheck=True), **settings)


def main(t, number):
    t.main(1 + t.seats * (number - 1), 1)


def ready(t):
    return t.seat == 1 and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority"


def resolve(t):
    t.advance(lambda: ready(t))


def field(t, who=1):
    return t.player(who)["battlefield"]


def one(cards, name):
    found, = [c for c in cards if c["name"] == name]
    return found


def opening(t, count, sizes):
    for v in t.views:
        assert v["mulliganCounts"] == count
        assert v["mulliganKept"] == [n is not None for n in sizes]
        assert v["mulliganHandSizes"] == [n or 0 for n in sizes]


def histories():
    with game({"Island": 60}) as t:
        t.choose("again")
        opening(t, [1, 0], [None, None])
        t.choose("keep")
        opening(t, [1, 0], [None, 7])
        t.choose("keep")
        t.choose(next(o for o in t.options if o.startswith("card:")))
        opening(t, [1, 0], [None, 7])  # Still a private selection.
        t.choose("ok")
        main(t, 1)
        opening(t, [1, 0], [6, 7])
        t.play(KEYS["Island"])
        t.main(2, 2)
        opening(t, [1, 0], [6, 7])
        assert [t.player(i)["handCount"] for i in (1, 2)] == [5, 8]
        t.send(dict(type="concede", seat=1))
        opening(t, [1, 0], [6, 7])

    # The first redraw is free even after two opponents concede.
    with game({"Island": 60}, 4, firstPlayerSeat=2) as t:
        for _ in range(8):
            t.choose("again")
        t.choose("keep")
        t.choose(next(o for o in t.options if o.startswith("card:")))
        t.send(dict(type="concede", seat=4))
        t.choose("ok")
        t.send(dict(type="concede", seat=3))
        t.choose("keep")
        t.choose(next(o for o in t.options if o.startswith("card:")))
        t.choose("ok")
        t.main(1, 2)
        opening(t, [2, 2, 2, 2], [6, 6, None, None])
        assert t.player(2)["handCount"] == 7

    # Exiling an opening hand to Serum Powder is not a redraw for London count.
    with game({"Serum Powder": 60}) as t:
        t.choose("yes")
        t.choose("no")
        t.choose("keep")
        t.choose("keep")
        main(t, 1)
        opening(t, [0, 0], [7, 7])
        assert len(t.player(1)["exileCards"]) == 7


def badges():
    with game({"Kessig Naturalist": 1, "Memnite": 2, "Mountain": 1, "Forest": 56}) as t:
        main(t, 1)
        assert not t.view.get("dayTime")
        t.play(KEYS["Mountain"])
        main(t, 2)
        t.play(KEYS["Forest"])
        t.play(KEYS["Kessig Naturalist"])
        resolve(t)
        for v in t.views:
            assert v["dayTime"] == "day"
            assert not one(v["players"][0]["battlefield"], "Kessig Naturalist")["backFace"]
        main(t, 3)
        for v in t.views:
            assert v["dayTime"] == "night"
            assert one(v["players"][0]["battlefield"], "Lord of the Ulvenwald")["backFace"]
        for _ in range(2):
            t.play(KEYS["Memnite"])
            resolve(t)
        t.main(6, 2)
        for v in t.views:
            assert v["dayTime"] == "day"
            assert not one(v["players"][0]["battlefield"], "Kessig Naturalist")["backFace"]

    with game({"Memnite": 1, "Birthday Escape": 5, "Island": 54}) as t:
        for number in range(1, 6):
            main(t, number)
            if number == 1:
                t.play(KEYS["Memnite"])
                resolve(t)
            t.play(KEYS["Island"])
            t.play(KEYS["Birthday Escape"])
            resolve(t)
            for v in t.views:
                you, opp = v["players"]
                bearer = one(you["battlefield"], "Memnite")
                assert you["ringLevel"] == min(4, number)
                assert you["ringTemptedCount"] == number
                assert you["ringBearerId"] == bearer["id"] and bearer["ringBearer"]
                assert not opp.get("ringLevel") and not opp.get("ringBearerId")

    with game({"Burnout Bashtronaut": 1, "Lightning Bolt": 1, "Mountain": 58}) as t:
        main(t, 1)
        t.play(KEYS["Mountain"])
        t.play(KEYS["Burnout Bashtronaut"])
        resolve(t)
        assert all(v["players"][0]["speed"] == 1 for v in t.views)
        main(t, 2)
        t.play(KEYS["Lightning Bolt"])
        t.choose("player:2")
        resolve(t)
        assert all(v["players"][0]["speed"] == 2 and not v["players"][1].get("speed") for v in t.views)


def belenon(seats, protector, accept):
    name = "Invasion of Belenon"
    back = "Belenon War Anthem"
    with game({name: 1, "Lightning Bolt": 1, "Plains": 4, "Mountain": 54}, seats) as t:
        for turn in range(1, 4):
            main(t, turn)
            t.play(KEYS["Plains"])
        t.play(KEYS[name])
        if seats > 2:
            t.advance(lambda: t.request["kind"] == "dialog")
            assert set(t.options.values()) == {f"席位 {i}" for i in range(2, seats + 1)}
            assert "防卫" in t.request["message"]
            t.choose(next(k for k, v in t.options.items() if v == f"席位 {protector}"))
        resolve(t)
        battle = one(field(t), name)
        for v in t.views:
            b = one(v["players"][0]["battlefield"], name)
            assert b["battle"] and b["defense"] == 5 and b["protectingPlayerSeat"] == protector
        main(t, 4)
        t.play(KEYS["Mountain"])
        t.play(KEYS["Lightning Bolt"])
        t.choose(key(battle))
        resolve(t)
        for v in t.views:
            b = one(v["players"][0]["battlefield"], name)
            assert b["defense"] == 2 and b["protectingPlayerSeat"] == protector
        t.advance(lambda: t.request["kind"] == "InputAttack")
        knight = one(field(t), "Knight Token")
        t.choose(f"attack:{knight['id']}:{key(battle)}")
        t.choose("ok")
        for v in t.views:
            attacker = one(v["players"][0]["battlefield"], "Knight Token")
            assert attacker["attacking"] and attacker["defenderKind"] == "card"
            assert attacker["defenderId"] == battle["id"]
        t.advance(lambda: bool(t.player(1)["exileCards"]) or t.view["phase"] == "MAIN2")
        assert t.request["kind"] == "InputConfirm" and set(t.options) == {"yes", "no"}
        assert t.request["sourceCard"]["name"] == back and "贝列侬战祷诗" in t.request["message"]
        t.choose("yes" if accept else "no")
        if accept:
            for v in t.views:
                item, = v["stackItems"]
                assert item["source"]["name"] == back and item["castFrom"] == "Exile"
                assert not item["source"].get("battle")
        t.advance(lambda: t.view["phase"] == "MAIN2" and ready(t))
        for v in t.views:
            player = v["players"][0]
            assert not any(c.get("battle") for c in player["battlefield"])
            assert one(player["battlefield"], "Knight Token")["power"] == (3 if accept else 2)
            if accept:
                assert one(player["battlefield"], back)["backFace"] and not player["exileCards"]
            else:
                assert one(player["exileCards"], name)


def alara(partitions):
    """Counter recipients are chosen on resolution, so a new token qualifies."""
    name = "Invasion of Alara"
    give_artifact = partitions in (0, 2)
    lands = ["Plains", "Island", "Swamp", "Forest", "Mountain"]
    opening_cards = "Memnite" if partitions > 0 else "Disenchant"
    pool = {name: 1, opening_cards: 3, **{n: 1 for n in lands[:-1]},
            "Mountain": 3, "Lightning Bolt": 3, "Disperse": 2, "Ornithopter": 41, "Shock": 3}
    with game(pool) as t:
        for i, land in enumerate(lands, 1):
            main(t, i)
            while any(c["name"] == "Memnite" for c in t.player(1)["hand"]):
                t.play(KEYS["Memnite"])
                resolve(t)
            t.play(KEYS[land])
            t.main(i * 2, 2)
            if i < 4:
                t.play(KEYS["Island"])
        main(t, 6)
        t.play(KEYS["Mountain"])
        t.play(KEYS[name])
        t.advance(lambda: t.request["kind"] == "InputSelectCardsFromList")
        t.choose(next(k for k in t.options if k.startswith("card:")))
        battle = key(one(field(t), name))
        t.choose("confirm-cards")
        t.choose(battle)
        resolve(t)
        assert one(field(t), name)["counters"][0]["count"] == 4
        t.play(KEYS["Lightning Bolt"])
        t.choose(battle)
        resolve(t)
        assert one(field(t), name)["counters"][0]["count"] == 1
        main(t, 7)
        t.play(KEYS["Lightning Bolt"])
        t.choose(battle)
        t.advance(lambda: bool(t.player(1)["exileCards"]) or t.view["phase"] == "MAIN2")
        assert t.request["kind"] == "InputConfirm" and "唤醒涡心" in t.request["message"]
        t.choose("yes")
        assert set(t.options) == {"cancel", "player:1", "player:2"}
        t.choose("player:2")
        assert set(t.options) == {"cancel", *(key(c) for c in field(t, 2))}
        t.choose("cancel")
        assert t.request["kind"] == "InputConfirm"
        t.choose("yes")
        t.choose("player:1")
        victim = field(t, 2)[0]
        t.choose(key(victim))
        before = t.player(1)["handCount"]
        for v in t.views:
            spell, = v["stackItems"]
            assert spell["source"]["name"] == "Awaken the Maelstrom"
            draw, destroy = spell["targets"]
            assert draw["playerSeat"] == 1 and destroy["card"]["id"] == victim["id"]
        if partitions <= 0:
            assert not any(c["creature"] for c in field(t))
        t.advance(lambda: t.request["kind"] == "InputSelectCardsFromList")
        assert t.player(1)["handCount"] == before + 2 and "神器" in t.request["message"]
        if give_artifact:
            t.choose(next(k for k, label in t.options.items() if label == "扑翼机"))
        t.choose("confirm-cards")
        assert "复制" in t.request["message"]
        originals = [key(c) for c in field(t) if c["creature"]]
        if give_artifact:
            assert key(one(field(t), "Ornithopter")) in originals
        t.choose(originals[-1] if originals else key(one(field(t), "Plains")))
        t.choose("confirm-cards")
        token, = [c for c in field(t) if c.get("token")]
        wanted = {}
        if partitions >= 0:
            assert t.request["kind"] == "InputSelectCardsFromList"
            assert "指示物" in t.request["message"]
            assert set(t.options) == {key(token), *originals}
            chosen = ([key(token)] + originals)[:max(1, partitions)]
            for k in chosen:
                t.choose(k)
            t.choose("confirm-cards")
            if partitions == 2:
                assert t.request["kind"] == "AssignAmount" and t.request["maxCount"] == 3
                t.choose("amount-sub:0")
                assert "confirm-amount" not in t.options
                t.choose("amount-add:1")
                t.choose("confirm-amount")
            wanted = dict(zip(chosen, {1: [3], 2: [1, 2], 3: [1, 1, 1]}[len(chosen)]))
        resolve(t)
        for v in t.views:
            a, b = v["players"]
            assert not any(c["id"] == victim["id"] for c in b["battlefield"])
            actual = {key(c): x["count"] for c in a["battlefield"]
                      for x in c.get("counters", []) if x["kind"] == "P1P1"}
            assert actual == wanted, (partitions, actual, wanted)


def run():
    histories()
    badges()
    belenon(2, 2, False)
    belenon(4, 4, True)
    for n in (-1, 0, 1, 2, 3):
        alara(n)


if __name__ == "__main__":
    run()
    print("PASS opening history, public states and siege choices")
