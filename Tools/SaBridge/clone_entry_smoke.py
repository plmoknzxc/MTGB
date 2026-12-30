"""Incoming copy effects cannot choose a permanent still entering the battlefield."""
from land_smoke import table
from levels_protocol import _cast, _choose, _field, _key, _main, _settle, _stack, _wait


def check(name, price, has_other):
    with table({"Island": 35, name: 20, "Memnite": 5}, 1, life=60) as t:
        for turn in range(1, price + 1):
            _main(t, turn, "Island")
            if turn == 1 and has_other:
                _cast(t, "Memnite")
        t.use("hand", name)
        if "choice:0" in t.options:
            t.choose("choice:0")
        _stack(t, name, "spell")
        _wait(t, lambda: t.request["kind"] in {"dialog", "InputConfirm", "InputSelectCardsFromList"}
              or not t.view["stackCount"])
        if t.request["kind"] == "dialog":
            _choose(t, "是")
        for _ in range(3):
            if t.request["kind"] != "InputConfirm":
                break
            t.choose("yes")
        if has_other:
            memnite = _key(_field(t, "Memnite"))
            assert t.request["kind"] == "InputSelectCardsFromList", t.request
            assert {k for k in t.options if k.startswith("card:")} == {memnite}, t.options
            t.choose(memnite)
            _settle(t)
            assert sum(c["name"] == "Memnite" for c in t.own["battlefield"]) == 2
        else:
            assert t.request["kind"] != "InputSelectCardsFromList", t.request
            _settle(t)
            assert name in t.own["graveyard"]


if __name__ == "__main__":
    for name, price in [("Clone", 4), ("Phantasmal Image", 2),
                        ("Waxen Shapethief", 4), ("Clever Impersonator", 4)]:
        for has_other in (False, True):
            check(name, price, has_other)
            print("PASS", name, has_other)
