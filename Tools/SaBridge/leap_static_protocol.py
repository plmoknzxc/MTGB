"""Two-seat casting, payment and permanent visibility for the static fixtures."""
from land_smoke import KEYS, table
from static_smoke import main
from wave_protocol import _resolve, _mana


def check(name, spec):
    from pipeline_smoke import pay
    land = "Mana Confluence"
    helper = "Goldmeadow Harrier" if name == "Thoughtweft Trio" else "Memnite"
    support = name in {"Thoughtweft Trio", "Clever Impersonator", "Darksteel Mutation",
                       "Gaseous Form", "Invisibility", "Blue Ward", "Green Ward", "Lignify",
                       "Fear of Isolation"}
    pool = {name: 10, helper: 6, land: 44} if support else {name: 12, land: 48}
    with table(pool, 1, life=40) as t:
        source = next(c for c in t.own["hand"] if c["name"] == name)
        assert source["printingKey"] == KEYS[name]
        if support and helper == "Memnite":
            _resolve(t, helper, t.use("hand", helper))
        if source["land"]:
            t.use("hand", name)
            assert any(c["printingKey"] == source["printingKey"] for c in t.own["battlefield"])
            return
        colors = _mana(source)
        rounds = len(colors) + (2 if name == "Fear of Exposure" else 0)
        for i in range(rounds):
            main(t, 1 + 2 * i)
            t.use("hand", land)
            if helper == "Goldmeadow Harrier" and i == 0:
                pay(t, ["W"])
                _resolve(t, helper, t.use("hand", helper))
        pay(t, colors)
        played = t.use("hand", name)
        assert played["id"] == source["id"]
        if name == "Thoughtweft Trio":
            assert all(any(s["source"]["printingKey"] == KEYS[name] for s in v["stackItems"])
                       for v in t.frame["views"])
            t.forward(lambda: "choice:0" in t.options)
            t.choose("choice:0")
            exiled = next(c for c in t.own["battlefield"] if c["name"] == helper)
            t.choose("card:" + str(exiled["id"]))
            t.choose("confirm-cards")
            main(t, 1 + 2 * (rounds - 1))
            assert any(c["name"] == helper for c in t.own["exileCards"])
            assert any(c["printingKey"] == KEYS[name] for c in t.own["battlefield"])
        else:
            _resolve(t, name, played)

