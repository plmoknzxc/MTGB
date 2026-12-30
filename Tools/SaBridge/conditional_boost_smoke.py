"""Check live status, stats and haste when an artifact enters and is sacrificed."""
from land_smoke import table
from counter_smoke import main
from pump_smoke import resolve


def artifact_bonus(first, metalcraft):
    name = "Ardent Recruit" if metalcraft else "Goblin Tomb Raider"
    land = "Plains" if metalcraft else "Mountain"
    needed = 3 if metalcraft else 1
    with table({land: 10, "Tormod's Crypt": 36, name: 14}, first) as t:
        t.use("hand", land)
        t.use("hand", name)
        resolve(t)
        initial, = [c for c in t.own["battlefield"] if c["name"] == name]

        def check(active):
            card, = [c for c in t.own["battlefield"] if c["id"] == initial["id"]]
            haste = active and not metalcraft
            assert (card["power"], card["toughness"]) == (
                (3, 3) if active and metalcraft else (2, 2) if haste else (1, 1 if metalcraft else 2))
            assert card["summoningSick"] != haste and card["hasSicknessState"]
            assert card.get("grantedKeywords", []) == card["keywords"] == (["HASTE"] if haste else [])
            assert card.get("hasStatBaseline", False) == active
            if active:
                assert (card["basePower"], card["baseToughness"]) == (initial["power"], initial["toughness"])

        check(False)
        for i in range(needed):
            t.use("hand", "Tormod's Crypt")
            check(False)
            resolve(t)
            check(i + 1 == needed)
        t.use("battlefield", "Tormod's Crypt")
        check(True)
        t.choose("cancel")
        check(True)
        t.use("battlefield", "Tormod's Crypt")
        t.choose("player:" + str(first))
        assert t.view["stackCount"] == 1
        check(False)
        resolve(t)
        check(False)


def paired_lands(first):
    # A single nonbasic land may meet both conditions at once.
    for land, power in [("Island",1), ("Mountain",2), ("Plains",2), ("Plateau",3)]:
        with table({"Forest":20, "Wild Nacatl":15, land:25}, first) as t:
            t.use("hand", "Forest")
            t.use("hand", "Wild Nacatl")
            resolve(t)
            main(t, 3)
            t.use("hand", land)
            for view in t.frame["views"]:
                c, = [c for c in view["players"][first-1]["battlefield"] if not c["land"]]
                assert c["power"] == c["toughness"] == power
                assert c.get("hasStatBaseline", False) == (power > 1)
                if power > 1:
                    assert c["basePower"] == c["baseToughness"] == 1


if __name__ == "__main__":
    for seat in (1, 2):
        artifact_bonus(seat, False)
        artifact_bonus(seat, True)
        paired_lands(seat)
        print("PASS continuous effects on entry, cancellation and sacrifice", seat)
