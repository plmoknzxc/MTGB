"""Cross-card menu regressions on the real worker, including both public views."""
from collections import Counter

from land_smoke import table


def riot_and_proliferate(first, add):
    # Neither creature has printed riot. The Vorrac's second choice must not
    # be mistaken for another riot or skip the optional land reveal.
    order = ["Mountain", "Forest", "Forest", "Rhythm of the Wild",
             "Memnite", "Contagious Vorrac"] + ["Forest"] * 54
    with table(Counter(order), first, main_order=order) as t:
        def main(turn):
            t.forward(lambda: t.seat == first and t.view["phase"] == "MAIN1"
                      and t.view["turn"] == turn and not t.view["stackItems"])

        def cast_with_riot(name, answer):
            t.use("hand", name)
            t.forward(lambda: t.request["kind"] == "InputConfirm" or t.view["phase"] != "MAIN1")
            assert t.seat == first and t.options == {"yes": "放置指示物", "no": "获得敏捷"}
            t.choose(answer)

        for i, land in enumerate(order[:3]):
            main(1 + 2*i)
            t.use("hand", land)
        t.use("hand", "Rhythm of the Wild")
        main(5)
        cast_with_riot("Memnite", "yes")
        main(7)
        cast_with_riot("Contagious Vorrac", "no")
        t.forward(lambda: "confirm-cards" in t.options or t.view["phase"] != "MAIN1")
        t.choose("confirm-cards")
        assert t.seat == first and t.request["kind"] == "InputSelectTargets"
        board = {c["name"]: c for c in t.own["battlefield"]}
        pick = "card:" + str(board["Memnite"]["id"])
        assert set(t.options) == {"ok", pick}
        t.choose("card:" + str(board["Contagious Vorrac"]["id"]), reject=True)
        t.choose(pick)
        assert "已选 1" in t.request["message"]
        t.choose(pick)
        assert "已选 0" in t.request["message"]
        if add:
            t.choose(pick)
        t.choose("ok")
        main(7)
        for view in t.frame["views"]:
            cards = {c["name"]: c for c in view["players"][first - 1]["battlefield"]}
            assert "HASTE" in cards["Contagious Vorrac"]["keywords"]
            assert cards["Memnite"]["power"] == 2 + int(add)
            assert cards["Memnite"]["toughness"] == 2 + int(add)


def temporary_attacker(first, accept):
    name = "Kinsbaile Balloonist"
    order = ["Plains", "Mountain", "Plains", "Plains", name, "Heat Shimmer", "Memnite"] + ["Plains"] * 53
    with table(Counter(order), first, main_order=order) as t:
        def main(turn):
            t.forward(lambda: t.seat == first and t.view["turn"] == turn and t.view["phase"] == "MAIN1")

        def key(n):
            return "card:" + str(next(c["id"] for c in t.own["battlefield"] if c["name"] == n))

        for i, land in enumerate(order[:4]):
            main(1 + 2*i)
            t.use("hand", land)
        t.use("hand", name)
        main(9)
        t.use("hand", "Memnite")
        t.forward(lambda: not t.view["stackItems"])
        t.use("hand", "Heat Shimmer")
        t.choose(key(name))
        t.forward(lambda: t.request["kind"] == "InputAttack")
        copy, = [c for c in t.own["battlefield"] if c["name"] == name and c.get("token")]
        t.choose(f"attack:{copy['id']}:player:{3-first}")
        t.choose("ok")
        assert t.request["kind"] == "InputSelectTargets"
        t.choose(key("Memnite"))
        t.forward(lambda: t.request["kind"] == "InputConfirm" or not t.view["stackItems"])
        assert t.seat == first and "飞行" in t.request["message"]
        t.choose("yes" if accept else "no")
        t.forward(lambda: not t.view["stackItems"])
        for view in t.frame["views"]:
            card, = [c for c in view["players"][first-1]["battlefield"] if c["name"] == "Memnite"]
            assert ("FLYING" in card["keywords"]) == accept


if __name__ == "__main__":
    for seat in (1, 2):
        for add_counter in (False, True):
            riot_and_proliferate(seat, add_counter)
            temporary_attacker(seat, add_counter)
    print("Granted riot, optional search, proliferate and temporary attacker, both seats and outcomes passed.")
