"""Run Henzie's granted and printed blitz costs through the SA commander protocol."""
import unittest
from collections import Counter

from commander_smoke import MOUNTAIN, game, key, registered

FOREST, SWAMP = "10E/380", "10E/372"
ROGRAKH, REYHAN, HENZIE = "CMR/197", "CMR/534", "NCC/2"
IKRA = "CMR/519"
GIANT, DECOY, CLUBBER = "10E/212", "SNC/156", "SNC/89"


def deck(commanders, top):
    order = top + [FOREST] * (100 - len(commanders) - len(top))
    return dict(registered(Counter(order), *commanders), mainOrder=order)


def card(t, zone, printing):
    return next(c for c in t.player(1)[zone] if c["printingKey"] == printing)


def setup(t, casts, leader):
    # Rograkh costs zero. Cast Reyhan before Henzie only in the two-partner case.
    for turn, land in enumerate((FOREST, MOUNTAIN, SWAMP)):
        t.main(1 + turn * t.seats, 1)
        t.play(land)
        if turn == 0 and casts and not leader:
            t.choose(key(card(t, "commanders", ROGRAKH)))
    if casts == 2:
        t.choose(key(card(t, "commanders", REYHAN)))
        t.main(1 + 3 * t.seats, 1)
    if leader:
        t.choose(key(card(t, "commanders", HENZIE)))
    else:
        t.play(HENZIE)
    t.main(1 + (3 + int(casts == 2)) * t.seats, 1)
    counts = [1] if leader else [int(casts > 0), int(casts == 2)]
    assert t.player(1)["commanderCastCounts"] == counts
    assert bool(card(t, "battlefield", HENZIE).get("commander")) == leader


def select_cast(t, source, blitz_cost, normal_cost=None, *, blitz=True):
    assert source in t.options, (source, t.options)
    before = t.player(1)
    t.choose(source)
    assert t.request["kind"] == "dialog", ("missing blitz choice", t.options)
    assert t.seat == 1 and "cancel" in t.options
    options = t.options
    blitz_label = f"急袭 {blitz_cost} · 获得敏捷"
    normal_label = f"正常施放 {normal_cost}"
    expected = [blitz_label] + ([normal_label] if normal_cost else [])
    assert sorted(v for k, v in options.items() if k != "cancel") == sorted(expected), (options, expected)
    t.choose("cancel")
    assert t.player(1) == before and not t.view["stackCount"]
    t.choose(source)
    assert t.options == options
    label = blitz_label if blitz else normal_label
    t.choose(next(k for k, v in options.items() if v == label))


def check(seats, printing, casts, *, leader=False, fourth=False, blitz=True):
    commanders = [HENZIE] if leader else [ROGRAKH, REYHAN]
    top = [FOREST, MOUNTAIN, SWAMP, printing] + ([] if leader else [HENZIE])
    decks = [deck(commanders, top)] + [deck(commanders, [])] * (seats - 1)
    with game(decks, saved=True) as t:
        setup(t, casts, leader)
        if printing == GIANT and not casts:
            assert key(card(t, "hand", printing)) not in t.options
        if fourth:
            t.play(FOREST)
            t.main(t.view["turn"], 1)
        # Only one Swamp is available. Night Clubber cannot be cast for {1}{B}{B}.
        normal = {GIANT: "{3}{R}" if fourth else None, DECOY: "{1}{G}", CLUBBER: None}[printing]
        cost = {
            GIANT: ("{3}{R}", "{2}{R}"),
            DECOY: ("{3}{G}", "{2}{G}"),
            CLUBBER: ("{2}{B}", "{1}{B}", "{B}"),
        }[printing][casts]
        before = t.player(1)
        select_cast(t, key(card(t, "hand", printing)), cost, normal, blitz=blitz)
        assert t.view["stackCount"] == 1
        # A granted blitz cost uses the creature's mana cost. The two printed
        # blitz costs differ from the creatures' normal costs.
        color, base = {GIANT: (MOUNTAIN, 4), DECOY: (FOREST, 4), CLUBBER: (SWAMP, 3)}[printing]
        paid = [c["printingKey"] for c in t.player(1)["battlefield"] if c["land"] and c["tapped"]]
        expected = base - casts if blitz else 4
        assert color in paid and len(paid) == expected, (printing, casts, expected, paid)
        assert not any(t.player(1)["manaPool"])
        t.main(t.view["turn"], 1)
        body = card(t, "battlefield", printing)
        assert ("HASTE" in body["keywords"]) == blitz
        t.advance(lambda: t.request["kind"] == "InputAttack" and t.seat == 1)
        assert (f"attack:{body['id']}:player:{seats}" in t.options) == blitz
        t.main(t.view["turn"] + 1, 2)
        after = t.player(1)
        assert after["commanderCastCounts"] == before["commanderCastCounts"]
        assert (body["id"] in {c["id"] for c in after["battlefield"]}) != blitz
        assert (printing in {c["printingKey"] for c in after["graveyardCards"]}) == blitz
        # Count the death draw independently of discarding to hand size at cleanup.
        assert after["libraryCount"] == before["libraryCount"] - int(blitz)


class HenzieTests(unittest.TestCase):
    def test_granted_blitz(self):
        for seats in (2, 4):
            for casts, leader, fourth, blitz in (
                (0, False, True, True),
                (1, True, False, True),
                (1, False, False, True),
                (1, False, True, True),
                (1, False, True, False),
            ):
                with self.subTest(seats=seats, casts=casts, leader=leader, fourth=fourth, blitz=blitz):
                    check(seats, GIANT, casts, leader=leader, fourth=fourth, blitz=blitz)

    def test_printed_blitz_below_mana_value_four(self):
        for seats in (2, 4):
            for printing in (DECOY, CLUBBER):
                with self.subTest(seats=seats, printing=printing):
                    check(seats, printing, 1)

    def test_both_partners_count(self):
        check(4, CLUBBER, 2)

    def test_blitz_from_command_zone(self):
        # Rograkh's earlier cast discounts Ikra. It does not impose tax on Ikra.
        commanders = [ROGRAKH, IKRA]
        first = deck(commanders, [FOREST, MOUNTAIN, SWAMP, HENZIE])
        with game([first] + [deck(commanders, [])] * 3, saved=True) as t:
            setup(t, 1, False)
            t.play(FOREST)
            t.main(17, 1)
            t.play(FOREST)
            before = t.player(1)
            select_cast(t, key(card(t, "commanders", IKRA)), "{2}{B}{G}", "{3}{B}{G}")
            assert t.view["stackCount"] == 1 and t.player(1)["commanderCastCounts"] == [1, 1]
            paid = [c["printingKey"] for c in t.player(1)["battlefield"] if c["land"] and c["tapped"]]
            assert len(paid) == 4 and SWAMP in paid and FOREST in paid
            t.main(17, 1)
            body = card(t, "battlefield", IKRA)
            assert body["commander"] and "HASTE" in body["keywords"]
            t.advance(lambda: t.request["kind"] == "dialog")
            assert t.view["phase"] == "END_OF_TURN" and t.seat == 1
            assert t.options["choice:0"] == "移回统帅区"
            t.choose("choice:0")
            t.main(18, 2)
            assert card(t, "commanders", IKRA)["commanderCastCount"] == 1
            assert t.player(1)["libraryCount"] == before["libraryCount"] - 1
            # Only Ikra's own tax applies. Both partners discount blitz.
            t.main(21, 1)
            select_cast(t, key(card(t, "commanders", IKRA)), "{3}{B}{G}", None)
            assert t.view["stackCount"] == 1 and t.player(1)["commanderCastCounts"] == [1, 2]
            assert sum(c["land"] and c["tapped"] for c in t.player(1)["battlefield"]) == 5


if __name__ == "__main__":
    unittest.main()
