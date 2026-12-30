"""Non-targeted mass effects, both seats, the stack and turn boundaries."""
from land_smoke import table
from pump_smoke import main, resolve


def board(view, seat):
    return [(c["power"], c["toughness"]) for c in view["players"][seat-1]["battlefield"]
            if c["name"] == "Ornithopter"]


def charge(first):
    with table({"Plains": 20, "Ornithopter": 24, "Charge": 16}, first) as t:
        t.use("hand", "Plains")
        t.use("hand", "Ornithopter")
        resolve(t)
        t.use("hand", "Charge")
        assert t.request["kind"] == "InputPassPriority"
        for v in t.frame["views"]:
            item, = v["stackItems"]
            assert not item.get("targets") and board(v, first) == [(0, 2)]
            assert item["description"] == "直到回合结束，由你操控的所有生物得+1/+1。"
        resolve(t)
        t.use("hand", "Ornithopter")
        resolve(t)
        for v in t.frame["views"]:
            assert sorted(board(v, first)) == [(0, 2), (1, 3)]
        main(t, 3)
        for v in t.frame["views"]:
            assert board(v, first) == [(0, 2), (0, 2)]


if __name__ == "__main__":
    for seat in (1, 2):
        charge(seat)
        print("PASS Charge resolution and expiration", seat)
