"""Commander protocol regressions for Henzie's blitz alongside other ways to play a card."""
import re
import unittest
from collections import Counter

from commander_smoke import MOUNTAIN, game, key
from henzie_smoke import FOREST, HENZIE, SWAMP, card, deck, setup

RATS, WARCHIEF, ENVOY, SABIN = "NCC/142", "SNC/165", "SNC/232", "FIC/154"
GEMRAZER, RANGER, UR_DRAGON, WARRIOR = "IKO/155", "ELD/212", "C17/48", "ZNR/134"

# Normal mana cost, printed blitz, Henzie's granted blitz. One command-zone cast
# reduces each blitz separately. Only Sabin's printed ability also discards.
COSTS = {
    RATS: ("{3}{B}", "{3}{B}", "{2}{B}"),
    WARCHIEF: ("{3}{G}{G}", "{3}{G}{G}", "{2}{G}{G}"),
    ENVOY: ("{1}{B}{R}{G}", "{1}{B}{R}{G}", "{B}{R}{G}"),
    SABIN: ("{4}{R}", "{1}{R}{R}", "{3}{R}"),
    "NCC/156": ("{3}{G}", "{1}{G}", "{2}{G}"),
    "SNC/138": ("{4}{G}", "{2}{G}", "{3}{G}"),
    "SNC/80": ("{4}{B}", "{2}{B}", "{3}{B}"),
    "SNC/112": ("{3}{R}", "{R}", "{2}{R}"),
    "NCC/149": ("{4}{R}", "{1}{R}", "{3}{R}"),
    "SNC/115": ("{3}{R}", "{1}{R}", "{2}{R}"),
    "SNC/117": ("{3}{R}{R}", "{2}{R}", "{2}{R}{R}"),
}


def mana(cost):
    return sum(int(c) if c.isdigit() else 1 for c in re.findall(r"\{([^}]+)\}", cost))


def open_menu(t, printing):
    before = t.player(1)
    src = key(card(t, "hand", printing))
    assert src in t.options, (printing, t.options)
    t.choose(src)
    assert t.request["kind"] == "dialog" and t.seat == 1, t.options
    options = t.options
    t.choose("cancel")
    assert t.player(1) == before and not t.view["stackCount"]
    t.choose(src)
    assert t.options == options
    return before, src


def cast_menu(t, printing, lands):
    setup(t, 1, True)
    for i in range(3, lands):
        turn = 1 + i * t.seats
        t.main(turn, 1)
        t.play(FOREST if printing == WARCHIEF or i == 4 else MOUNTAIN)
        t.main(turn, 1)
    return open_menu(t, printing)


def blitz_option(t, cost):
    matches = [k for k, text in t.options.items()
               if "急袭" in text and re.findall(r"(?:\{[^}]+\})+", text) == [cost]]
    assert len(matches) == 1, (cost, t.options)
    return matches[0]


def check_cast(t, printing, lands, printed):
    before, src = cast_menu(t, printing, lands)
    cost = COSTS[printing][1 if printed else 2]
    option = blitz_option(t, cost)
    t.choose(option)
    spent = {src}
    if printed and printing == SABIN:
        assert t.request["kind"] == "InputSelectCardsFromList" and t.seat == 1
        discard = key(card(t, "hand", FOREST))
        assert src not in t.options
        t.choose(discard)
        t.choose("cancel")
        assert t.player(1) == before and not t.view["stackCount"]
        t.choose(src)
        t.choose(option)
        t.choose(discard)
        t.choose("ok")
        spent.add(discard)
    assert t.view["stackCount"] == 1, t.options
    player = t.player(1)
    assert {key(c) for c in player["hand"]} == {key(c) for c in before["hand"]} - spent
    paid = Counter(c["printingKey"] for c in player["battlefield"] if c["land"] and c["tapped"])
    assert sum(paid.values()) == mana(cost) and not any(player["manaPool"]), (cost, paid)
    for symbol, land in (("B", SWAMP), ("G", FOREST), ("R", MOUNTAIN)):
        assert paid[land] >= cost.count(symbol), (cost, paid)
    check_blitz(t, printing, before)


def check_blitz(t, printing, before):
    turn = t.view["turn"]
    t.main(turn, 1)
    body = card(t, "battlefield", printing)
    assert "HASTE" in body["keywords"]
    t.advance(lambda: t.request["kind"] == "InputAttack" and t.seat == 1)
    assert f"attack:{body['id']}:player:{t.seats}" in t.options
    # Don't deal combat damage. Rats must stay in the graveyard and Envoy
    # must not exile extra cards from the library.
    if printing == WARCHIEF:
        # Both the Rhino and the blitz draw trigger on the same death.
        t.advance(lambda: t.request["kind"] == "OrderAbilities" or t.view["turn"] != turn)
        order = [int(k.split(":")[1]) for k in t.options if k.startswith("order:")]
        assert t.seat == 1 and len(order) == 2, t.options
        t.send(dict(type="respond", seat=1, requestId=t.request["requestId"],
                    option="submit-order", order=order))
    t.main(turn + 1, 2)
    after = t.player(1)
    assert body["id"] not in {c["id"] for c in after["battlefield"]}
    assert printing in {c["printingKey"] for c in after["graveyardCards"]}
    assert after["libraryCount"] == before["libraryCount"] - 1
    assert after["commanderCastCounts"] == before["commanderCastCounts"]
    if printing == WARCHIEF:
        assert after["life"] == before["life"] + 3
        assert any(c["power"] == c["toughness"] == 4 for c in after["battlefield"])


def match(seats, printing):
    top = [FOREST, MOUNTAIN, SWAMP, printing, MOUNTAIN, SWAMP]
    return game([deck([HENZIE], top)] + [deck([HENZIE], [])] * (seats - 1), saved=True)


class DualBlitzTests(unittest.TestCase):
    def test_both_choices_at_five_mana(self):
        for printing, (normal, printed, granted) in COSTS.items():
            with self.subTest(printing=printing), match(4, printing) as t:
                cast_menu(t, printing, 5)
                self.assertIn(f"正常施放 {normal}", t.options.values())
                first = blitz_option(t, printed)
                second = blitz_option(t, granted)
                self.assertNotEqual(first, second)
                self.assertEqual(len(t.options), 4, t.options)
                self.assertEqual("弃" in t.options[first], printing == SABIN)
                self.assertNotIn("弃", t.options[second])

    def test_only_granted_blitz_is_affordable(self):
        for seats in (2, 4):
            for printing in (RATS, WARCHIEF, ENVOY):
                with self.subTest(seats=seats, printing=printing), match(seats, printing) as t:
                    check_cast(t, printing, mana(COSTS[printing][2]), printed=False)

    def test_pay_distinct_costs(self):
        for seats in (2, 4):
            for printing in (RATS, SABIN):
                for printed in (True, False):
                    with self.subTest(seats=seats, printing=printing, printed=printed), match(seats, printing) as t:
                        check_cast(t, printing, 4, printed)

    def test_graveyard_recast_chooses_discard(self):
        for seats in (2, 4):
            with self.subTest(seats=seats), match(seats, SABIN) as t:
                check_cast(t, SABIN, 4, printed=True)
                turn = t.view["turn"] + seats - 1
                t.main(turn, 1)
                src = key(card(t, "graveyardCards", SABIN))
                before = t.player(1)
                discard = key(card(t, "hand", SWAMP))
                # Graveyard permission used to submit the first observed payment.
                for cancel in (True, False):
                    t.choose(src)
                    if t.request["kind"] == "dialog":
                        option = blitz_option(t, COSTS[SABIN][1])
                        self.assertIn("弃", t.options[option])
                        t.choose(option)
                    self.assertEqual(t.request["kind"], "InputSelectCardsFromList")
                    self.assertEqual(t.seat, 1)
                    self.assertIn(key(card(t, "hand", FOREST)), t.options)
                    t.choose(discard)
                    if cancel:
                        t.choose("cancel")
                        self.assertEqual(t.player(1), before)
                        self.assertEqual(t.view["stackCount"], 0)
                    else:
                        t.choose("ok")
                self.assertEqual(t.view["stackCount"], 1)
                self.assertEqual({key(c) for c in t.player(1)["hand"]},
                                 {key(c) for c in before["hand"]} - {discard})
                t.main(turn, 1)
                self.assertIn("HASTE", card(t, "battlefield", SABIN)["keywords"])
                t.main(turn + 1, 2)
                self.assertEqual(t.player(1)["libraryCount"], before["libraryCount"] - 1)


class OtherWaysToPlayTests(unittest.TestCase):
    def test_mutate_retains_targeting(self):
        for seats in (2, 4):
            with self.subTest(seats=seats), match(seats, GEMRAZER) as t:
                before, src = cast_menu(t, GEMRAZER, 5)
                self.assertEqual(len(t.options), 4, t.options)
                blitz = blitz_option(t, "{2}{G}")
                t.choose(next(k for k, label in t.options.items() if "合变" in label))
                self.assertEqual(t.request["kind"], "InputSelectTargets")
                self.assertIn(key(card(t, "battlefield", HENZIE)), t.options)
                t.choose("cancel")
                self.assertEqual(t.player(1), before)
                if src in t.options:
                    t.choose(src)
                t.choose(blitz)
                self.assertEqual(t.view["stackCount"], 1)
                check_blitz(t, GEMRAZER, before)

    def test_adventure_same_cost_as_creature(self):
        # Four hybrid symbols on both faces. Labels must not collapse into
        # one "normal" cast, even with no generic mana to discount.
        top = [FOREST, MOUNTAIN, SWAMP, RANGER, HENZIE]
        for seats in (2, 4):
            decks = [deck([UR_DRAGON], top)] + [deck([HENZIE], [])] * (seats - 1)
            with self.subTest(seats=seats), game(decks, saved=True) as t:
                for i, land in enumerate((FOREST, MOUNTAIN, SWAMP, FOREST, FOREST, FOREST)):
                    t.main(1 + i * seats, 1)
                    t.play(land)
                    if i == 2:
                        t.play(HENZIE)
                t.main(t.view["turn"], 1)
                before, _ = open_menu(t, RANGER)
                self.assertEqual(len(t.options), 4, t.options)
                self.assertTrue(any("急袭" in label for label in t.options.values()))
                t.choose(next(k for k, label in t.options.items() if "历险" in label))
                self.assertEqual(t.view["stackCount"], 1)
                t.main(t.view["turn"], 1)
                board = t.player(1)["battlefield"]
                self.assertFalse(any(c["printingKey"] == RANGER for c in board))
                self.assertEqual(len(board), len(before["battlefield"]) + 2)

    def test_modal_land_before_and_after_land_drop(self):
        for seats in (2, 4):
            for play_land in (True, False):
                with self.subTest(seats=seats, play_land=play_land), match(seats, WARRIOR) as t:
                    setup(t, 1, True)
                    for _ in range(3):
                        t.play(FOREST)
                        t.main(t.view["turn"] + seats, 1)
                    if not play_land:
                        t.play(FOREST)
                        t.main(t.view["turn"], 1)
                    before, _ = open_menu(t, WARRIOR)
                    self.assertEqual(len(t.options), 3 + int(play_land), t.options)
                    blitz = blitz_option(t, "{4}{R}")
                    if play_land:
                        t.choose(next(k for k, label in t.options.items() if "尖峰" in label or "地牌" in label))
                        self.assertEqual(t.view["stackCount"], 0)
                        land = card(t, "battlefield", WARRIOR)
                        self.assertTrue(land["land"] and land["tapped"])
                    else:
                        t.choose(blitz)
                        self.assertEqual(t.view["stackCount"], 1)
                        self.assertEqual(sum(c["land"] and c["tapped"] for c in t.player(1)["battlefield"]), 5)
                        check_blitz(t, WARRIOR, before)


if __name__ == "__main__":
    unittest.main()
