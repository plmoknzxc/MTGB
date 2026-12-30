"""Play a full Modern mirror against the SA bot, including choices during payment."""
from collections import Counter

from printing_smoke import deck
from smoke import duel


# Freeze the 60 + 15 sample here so this test works without a local Decks directory.
MAIN = {
    "2X2/351": 4, "MB2/16": 4, "MH2/337": 4, "2ED/55": 4, "HOC/179": 4,
    "EXP/16": 4, "MH3/325": 4, "MH3/403": 4, "10E/368": 4, "CLU/277": 4,
    "BBD/132": 4, "SOS/49": 4, "CLU/280": 1, "10E/364": 1, "EXP/22": 2,
    "MKM/264": 2, "2X2/346": 3, "BLC/92": 3,
}
SIDE = {
    "ELD/58": 1, "BIG/27": 1, "DOM/207": 1, "DSK/248": 1, "2X2/280": 2,
    "MAR/55": 2, "OTJ/15": 3, "MH3/54": 4,
}


def inspect(frame):
    for i, view in enumerate(frame["views"]):
        assert view["formatId"] == "modern"
        assert not view["players"][1-i]["sideboardCards"]
        side = view["players"][i]["sideboardCards"]
        assert Counter(c["printingKey"] for c in side) == SIDE


def choose(req, view):
    own = view["players"][0]
    options = [c for c in req["options"] if not c.get("disabled")]
    ids = [c["id"] for c in options]
    kind = req["kind"]
    if "keep" in ids:
        return "keep"
    if kind == "InputPassPriority":
        hand = {f"card:{c['id']}": c for c in own["hand"]}
        playable = [key for key in ids if key in hand]
        return next((key for key in playable if hand[key]["land"]), playable[0] if playable else "ok")
    if kind == "InputAttack":
        if "attack-all" in ids and not any(c["attacking"] for c in own["battlefield"]):
            return "attack-all"
        return "ok"
    if kind == "InputBlock" or "ok" in ids:
        return "ok"
    if kind == "InputSelectTargets":
        if "player:2" in ids:
            return "player:2"
        return next(key for key in ids if key.startswith(("stack:", "card:")))
    if kind == "InputSelectCardsFromList":
        return next(c["id"] for c in options if not c.get("selected") and c["id"].startswith("card:"))
    if kind in ("Surveil", "dialog", "RevealCards", "InputConfirm"):
        return ids[0]
    raise AssertionError((kind, ids))


if __name__ == "__main__":
    assert sum(MAIN.values()) == 60 and sum(SIDE.values()) == 15
    sample = dict(deck(MAIN), sideboard=deck(SIDE)["cards"])
    for first in (1, 2):
        seen = set()

        def decide(request, view):
            seen.add(request["kind"])
            return choose(request, view)

        facts, outcome = duel(819, first, decks=[sample, sample], inspect=inspect,
                              format_id="modern", choose=decide)
        assert {"stack", "damage"} <= facts
        assert {"InputAttack", "InputSelectTargets", "InputSelectCardsFromList"} <= seen, seen
        print("PASS Modern mirror", first, outcome)
