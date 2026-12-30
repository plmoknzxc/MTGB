"""Real SA games for Arena Brawl and Duel Commander. No injected actions or state."""
from collections import Counter
from commander_smoke import DOG, PLAINS, MOUNTAIN, registered, key, game

SRAM = "KLR/32"
SAW = "BRR/7"
HUMILIATION = "HBG/25"
MEMNITE = "DCI/61"
BEACON = "C15/56"
PARTNERS = ("CMR/197", "NEC/32")


def ordered(top, *leaders, land=PLAINS):
    cards = top + [land] * (100 - len(leaders) - len(top))
    d = registered(dict(Counter(cards)), *leaders)
    d["mainOrder"] = cards
    return d


def reset(clear, arena=True):
    a = ordered([SAW], SRAM)
    b = ordered([MEMNITE, HUMILIATION], DOG)
    with game([a, b], saved=True, brawl=arena) as t:
        for turn, seat in [(1, 1), (2, 2), (3, 1), (4, 2)]:
            t.main(turn, seat)
            t.play(PLAINS)
            if turn == 2:
                t.play(MEMNITE)
                t.main(turn, seat)
                t.choose(key(t.player(2)["commanders"][0]))
            elif turn == 3:
                t.choose(key(t.player(1)["commanders"][0]))
        t.play(HUMILIATION)
        leader = next(c for c in t.player(1)["battlefield"] if c["printingKey"] == SRAM)
        t.choose(key(leader))
        t.advance(lambda: t.request["kind"] == "dialog")
        assert t.seat == 1 and t.options["choice:1"] == "留在坟墓场", t.options
        t.choose("choice:0")
        if arena:
            r = t.request
            assert r["kind"] == "InputConfirm" and t.seat == 1, (r["kind"], t.seat, t.options)
            assert r["message"] == "Remove all perpetual modifications from your commander?"
            assert r["sourceCard"]["commander"] and r["sourceCard"]["printingKey"] == SRAM
            assert r["sourceCardId"] == t.player(1)["commanders"][0]["id"]
            assert t.options == {"ok":"清除永久改动", "cancel":"保留永久改动"}
            t.choose("ok" if clear else "cancel")
        assert t.request["kind"] != "InputConfirm"
        t.main(5, 1)
        t.play(PLAINS)
        leader = key(t.player(1)["commanders"][0])
        assert leader not in t.options and t.player(1)["commanderCastCounts"] == [1]
        t.main(7, 1)
        t.play(PLAINS)
        t.choose(leader)
        t.main(7, 1)
        assert t.player(1)["commanderCastCounts"] == [2]
        n = len(t.player(1)["hand"])
        t.play(SAW)
        t.main(7, 1)
        assert len(t.player(1)["hand"]) == n - 1 + int(clear), t.player(1)["hand"]


def mulligan(arena, repeats):
    with game([ordered([], DOG)]*2, brawl=arena) as t:
        assert all(p["life"] == (25 if arena else 20) for p in t.view["players"])
        for i in range(repeats):
            assert t.seat == 1
            t.choose("again")
            if i == 0:
                assert t.seat == 2
                t.choose("keep")
        t.choose("keep")
        assert (t.request["kind"] == "InputLondonMulligan") == (repeats > int(arena))
        if t.request["kind"] == "InputLondonMulligan":
            t.choose(next(k for k in t.options if k.startswith("card:")))
            t.choose("ok")
        t.main(1, 1)
        assert len(t.player(1)["hand"]) == 7 - max(0, repeats - int(arena))


def bounce_twice(keep):
    # The same physical commander gets a new decision only on a new return.
    island, bounce, disperse = "10E/368", "ANB/36", "M19/50"
    a = ordered([SAW], SRAM)
    b = ordered([bounce, disperse, island, "BRR/37", HUMILIATION], "DOM/202")
    with game([a, b], saved=True, brawl=True) as t:
        t.main(1, 1)
        t.play(PLAINS)
        t.main(2, 2)
        t.play(PLAINS)
        t.play("BRR/37")
        t.main(3, 1)
        t.play(PLAINS)
        t.choose(key(t.player(1)["commanders"][0]))
        t.main(4, 2)
        t.play(island)
        def target(spell):
            t.play(spell)
            t.choose(key(next(c for c in t.player(1)["battlefield"] if c.get("commander"))))
        def back(spell):
            target(spell)
            t.advance(lambda: t.request["kind"] == "dialog")
            assert t.seat == 1 and t.options["choice:1"] == "移回手上"
            t.choose("choice:0")
        target(HUMILIATION)
        t.main(4, 2)
        back(bounce)
        assert t.request["kind"] == "InputConfirm" and t.seat == 1
        t.choose("cancel" if keep else "ok")
        t.main(5, 1)
        t.play(PLAINS)
        t.main(7, 1)
        t.play(PLAINS)
        t.choose(key(t.player(1)["commanders"][0]))
        t.main(8, 2)
        back(disperse)
        assert (t.request["kind"] == "InputConfirm") == keep
        if keep:
            assert t.seat == 1
            t.choose("ok")
        assert t.player(1)["commanderCastCounts"] == [2]


def partner_in_hand(first_from_zone):
    with game([ordered([BEACON], *PARTNERS), ordered([], DOG)], saved=True) as t:
        t.main(1, 1)
        t.play(BEACON)
        t.choose(key(t.player(1)["battlefield"][0]))
        t.choose("choice:0")
        t.advance(lambda:t.request["kind"] == "InputSelectCardsFromList")
        assert {o["card"]["printingKey"] for o in t.request["options"]} == set(PARTNERS)
        t.choose(key(next(c for c in t.player(1)["commanders"] if c["printingKey"] == PARTNERS[0])))
        t.choose("confirm-cards")
        if t.request["kind"] == "dialog":
            assert t.options["choice:1"] == "移回手上"
            t.choose("choice:1")
        t.main(1, 1)
        if not first_from_zone:
            t.play(PARTNERS[0])
        t.main(3, 1)
        t.play(PLAINS)
        t.choose(key(t.player(1)["commanders"][0]))
        t.main(3, 1)
        if first_from_zone:
            t.play(PARTNERS[0])
            t.main(3, 1)
        assert t.player(1)["commanderCastCounts"] == [0,1]
        assert {c["printingKey"] for c in t.player(1)["battlefield"] if c.get("commander")} == set(PARTNERS)


def locked_partner():
    with game([ordered([], *PARTNERS), ordered([], DOG)], saved=True) as t:
        t.main(1, 1)
        t.play(PLAINS)
        both = t.player(1)["commanders"]
        assert len(both) == 2 and all(key(c) in t.options for c in both)
        t.choose(key(next(c for c in both if c["printingKey"] == PARTNERS[0])))
        t.main(1, 1)
        assert key(t.player(1)["commanders"][0]) not in t.options


def damage(arena):
    a = ordered([], DOG)
    b = ordered(["MM3/14"], SRAM)
    with game([a, b], saved=True, brawl=arena) as t:
        t.main(1, 1)
        t.play(PLAINS)
        t.choose(key(t.player(1)["commanders"][0]))
        t.main(2, 2)
        t.play(PLAINS)
        for hit in range(1, 12):
            t.main(1 + hit*2, 1)
            t.play(PLAINS)
            t.advance(lambda: t.request["kind"] == "InputAttack" and t.seat == 1)
            attacker = next(c for c in t.player(1)["battlefield"] if c.get("commander"))
            t.choose(f"attack:{attacker['id']}:player:2")
            t.choose("ok")
            t.main(2 + hit*2, 2)
            t.play(PLAINS)
            if hit == 1 and not arena:
                t.play("MM3/14")
                t.main(4, 2)
            assert not t.player(2)["eliminated"] and t.player(2)["life"] == (25 if arena else 24) - 2*hit


if __name__ == "__main__":
    locked_partner()
    partner_in_hand(False)
    partner_in_hand(True)
    bounce_twice(False)
    bounce_twice(True)
    for arena in (True, False):
        mulligan(arena, 1)
        if arena:
            mulligan(True, 2)
            reset(True)
        reset(False, arena)
        damage(arena)
    print("PASS Brawl reset, keep, tax, mulligan and damage, Duel Commander controls")
