"""Reproduce the batch 155 simultaneous loss through both seat projections."""
from printing_smoke import deck
from replay_limited import Driver
from smoke import duel


def check():
    # Preserve both the printing identity and deck order of the original replay.
    common = {"DCI/61": 8, "10E/336": 4, "H1R/38": 2, "CMR/721": 7}
    first = {"ODY/244": 3, "C19/151": 3, "ODY/226": 3}
    second = {"FIN/8": 3, "EMA/25": 3, "ODY/251": 3}
    decks = [
        dict(deck({**first, **common, "10E/380": 4, "10E/376": 6}), sideboard=[]),
        dict(deck({**second, **common, "10E/364": 7, "10E/376": 1, "10E/380": 2}), sideboard=[]),
    ]
    driver = Driver([*first, *second], play_responses=True, play_graveyard=True)
    prior = None

    def inspect(frame):
        nonlocal prior
        if frame["type"] == "ended":
            for old, final in zip(prior["views"], frame["views"]):
                assert [p["life"] for p in old["players"]] == [1, 1]
                spell, = old["stackItems"]
                assert spell["source"]["printingKey"] == "ODY/226"  # Volcanic Spray
                assert [p["life"] for p in final["players"]] == [0, 0]
                assert not final["stackItems"]
        prior = frame

    _, result = duel(819, 1, decks=decks, format_id="draft", choose=driver.choose,
                     inspect=inspect, allow_lethal_draw=True)
    assert result == (21, 0)
    print("PASS simultaneous lethal", result, driver.trace.hexdigest())


if __name__ == "__main__":
    check()
