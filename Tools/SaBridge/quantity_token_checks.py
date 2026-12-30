"""Check variable token spells with normal seat actions and public zone state."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from frontier_checks import key, until
from variable_smoke import numeric


def check(name, spec):
    from pipeline_smoke import pay
    kind = spec["target"].removeprefix("quantity_")
    cost = spec["lines"][0].split(":")[1].split()
    # Each X in the cost takes the same chosen value.
    symbols = [("2" if c == "X" else c) for c in cost]
    price = "".join("G" * int(c) if c.isdigit() else c for c in symbols)
    if kind == "converge":
        price = "UUBR"
    helper, mana = {
        "zero": ("Glorious Anthem", "WWG"), "life": ("Chaplain's Blessing", "W"),
        "power": ("Giant Spider", "GGGG"), "toughness": ("Giant Spider", "GGGG"),
        "death": ("Shock", "R"), "attack": ("Memnite", ""),
    }.get(kind, ("Tormod's Crypt", ""))
    land = "Mana Confluence"
    pool = {name: 12, helper: 4, land: 44}
    if kind == "death":
        pool.update({"Memnite": 18, land: 26})
    if kind == "attack":
        pool.update({helper: 18, land: 30})
    with table(pool, 1, life=100, opponent={"Island": 60}) as t:
        before = kind in ("zero", "power", "toughness", "attack")
        n = max(len(price) + (len(mana) if not before else 0), len(mana) + int(before))
        for i in range(n):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", land)
            if before and i == n - 2:
                pay(t, mana)
                t.use("hand", helper)
                main(t, turn)
                if kind == "attack":
                    t.use("hand", helper)
                    main(t, turn)
            if i == 0 and kind == "death":
                t.use("hand", "Memnite")
                main(t, turn)
        if kind in ("life", "death"):
            pay(t, mana)
            t.use("hand", helper)
            if kind == "death":
                t.choose(key(permanent(t.own, "Memnite")))
            main(t, turn)
        if kind == "attack":
            until(t, lambda: t.request["kind"] == "InputAttack")
            for card in t.own["battlefield"]:
                if card["name"] == helper:
                    t.choose(f"attack:{card['id']}:player:2")
            t.choose("ok")
        pay(t, price)
        opening = t.own
        t.use("hand", name)
        if "X" in cost:
            numeric(t, 2, True)
            t.choose("cancel")
            assert t.own == opening
            t.use("hand", name)
            t.choose("choice:2")
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["kind"] == "spell" and item["source"]["printingKey"] == KEYS[name]
            assert item["description"] == spec["trigger"]
            if "X" in cost:
                assert item["hasXValue"] and item["xValue"] == 2
        until(t, lambda: not t.view["stackCount"])
        amount = spec["ops"][0][1]
        size = {"size": 2, "double": 2, "power": 2, "toughness": 4, "wolf": 2,
                "dino": 6, "wall": 5, "life": 2}.get(kind, 1)
        for view in t.frame["views"]:
            made = [c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len({c["id"] for c in made}) == len(made) == amount, (name, len(made))
            assert not any(c.get("token") for c in view["players"][1]["battlefield"])
            for obj in made:
                assert obj["tokenSourcePrintingKey"] == KEYS[name] and not obj["printingKey"]
                assert obj["ownerSeat"] == 1 and not obj["tapped"]
                pt = (3, 1) if kind == "exile" else (size, size)
                assert (obj["power"], obj["toughness"]) == pt, (name, obj["power"], obj["toughness"])
        if kind in ("wall", "humans", "exile"):
            until(t, lambda: t.view["stackCount"])
            item, = t.view["stackItems"]
            assert ("放逐" if kind == "exile" else "牺牲") in item["description"]
            until(t, lambda: not t.view["stackCount"])
            assert not any(c.get("token") for c in t.own["battlefield"])
            check_expiry_order(name, price, amount, "放逐" if kind == "exile" else "牺牲")
        if kind == "prowess":
            main(t, turn)
            t.use("hand", helper)
            from delve_smoke import submit
            until(t, lambda: t.request["kind"] == "OrderAbilities")
            order = [o["ability"] for o in t.request["options"] if o["id"].startswith("order:")]
            assert {o["source"]["id"] for o in order} == {c["id"] for c in made}
            assert all("+1/+1" in o["description"] for o in order)
            submit(t, [2, 1])
            assert t.view["stackCount"] == 3
            assert sum("+1/+1" in it["description"] for it in t.view["stackItems"]) == 2
            main(t, turn)
            assert [c["power"] for c in t.own["battlefield"] if c.get("token")] == [2, 2]


def check_expiry_order(name, mana, qty, action):
    """Each of two casts has a separate delayed trigger with its own objects."""
    from delve_smoke import submit
    from pipeline_smoke import pay
    land = "Mana Confluence"
    for order in ([1, 2], [2, 1]):
        with table({name: 18, land: 42}, 1, life=100, opponent={"Island": 60}) as t:
            def tokens():
                return {c["id"] for c in t.own["battlefield"] if c.get("token")}

            for i in range(2 * len(mana)):
                turn = 1 + 2*i
                main(t, turn)
                t.use("hand", land)
            groups = []
            for _ in range(2):
                pay(t, mana)
                previous = tokens()
                t.use("hand", name)
                main(t, turn)
                groups.append(tokens() - previous)
                assert len(groups[-1]) == qty
            until(t, lambda: t.request["kind"] == "OrderAbilities")
            choices = [o["ability"] for o in t.request["options"] if o["id"].startswith("order:")]
            assert len(choices) == 2
            for item in choices:
                assert item["source"]["name"] == name
                assert action in item["description"] and not item["description"].startswith("派出")
            submit(t, order)
            assert t.view["stackCount"] == 2
            assert all(i["description"] == choices[0]["description"] for i in t.view["stackItems"])
            until(t, lambda: t.view["stackCount"] == 1)
            assert tokens() in groups
            until(t, lambda: not t.view["stackCount"])
            assert not tokens()

