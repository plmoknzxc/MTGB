"""Exercise two registered commander slots independently of host legality checks.

The test injects two different generals at the protocol boundary. This is not
a claim that the two cards have partner, or that a room accepts this pair.
"""
from commander_smoke import DOG, MOUNTAIN, PLAINS, game, key, registered

ROGRAKH = "CMR/197"


def verify_pair(seats):
    first = registered({PLAINS: 98}, DOG, ROGRAKH)
    other = registered({MOUNTAIN: 99}, ROGRAKH)
    with game([first] + [other] * (seats - 1)) as t:
        t.main(1, 1)
        t.play(PLAINS)
        dog, kobold = t.player(1)["commanders"]
        assert key(dog) in t.options and key(kobold) in t.options
        t.choose(key(kobold))
        t.advance(lambda: t.seat == 1 and not t.view["stackCount"])
        assert t.player(1)["commanderCastCounts"] == [0, 1]
        assert key(dog) in t.options if seats == 4 else key(dog) not in t.options
        if seats == 4:
            t.choose(key(dog))
            assert t.player(1)["commanderCastCounts"] == [1, 1]
        assert all(t.player(i)["commanderCastCounts"] == [0] for i in range(2, seats + 1))


if __name__ == "__main__":
    verify_pair(2)
    verify_pair(4)
    print("PASS two commander slots, Duel lock and independent cast counters")
