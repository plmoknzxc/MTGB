"""Real two-seat counter effects via the existing target, stack and stat fields."""
from equipment_smoke import key, main, resolve, table


def check(t, source, kind, target, desc, positive):
    for view in t.frame["views"]:
        item, = view["stackItems"]
        assert item["kind"] == kind and item["source"]["name"] == source
        assert item["description"] == desc
        if kind == "ability" and source == "Chronomaton":
            assert not item.get("targets")
        else:
            dest, = item["targets"]
            assert dest["kind"] == "card" and dest["id"] == target["id"]
    resolve(t)
    change = 1 if positive else -1
    for view in t.frame["views"]:
        field = view["players"][t.first-1]["battlefield"]
        card = next(c for c in field if c["id"] == target["id"])
        assert card["counters"] == [dict(kind="P1P1" if positive else "M1M1",
                                         label="+1/+1" if positive else "-1/-1", count=1)]
        assert card["hasStatBaseline"]
        for field in ("Power", "Toughness"):
            assert card["base" + field] == target[field.lower()]
            assert card[field.lower()] == target[field.lower()] + change


def run(first):
    thopter = "Ornithopter"
    with table({"Forest": 20, thopter: 20, "Battlegrowth": 20}, first) as t:
        main(t, 1)
        t.use("hand", "Forest")
        t.use("hand", thopter)
        resolve(t)
        target = next(c for c in t.own["battlefield"] if c["name"] == thopter)
        desc = "在目标生物上放置1个+1/+1指示物。"
        for attempt in range(2):
            t.use("hand", "Battlegrowth")
            assert t.request["abilityText"] == desc and set(t.options) == {key(target), "cancel"}
            t.choose("cancel" if not attempt else key(target))
        check(t, "Battlegrowth", "spell", target, desc, True)
    for name, land, cost in [("Chronomaton", "Island", 1), ("Baleful Ammit", "Swamp", 3),
                             ("Gnarled Effigy", "Forest", 4)]:
        deck = {land: 30, name: 15, thopter: 15} if first == 1 else {land: 27, name: 15, thopter: 18}
        with table(deck, first) as t:
            for turn in range(1, 2 * cost, 2):
                main(t, turn)
                t.use("hand", land)
                if turn == 1:
                    t.use("hand", thopter)
                    resolve(t)
            t.use("hand", name)
            t.choose("ok")
            t.choose("ok")
            target = next(c for c in t.own["battlefield"] if c["name"] == thopter)
            source = next(c for c in t.own["battlefield"] if c["name"] == name)
            if name == "Baleful Ammit":
                desc = "在目标由你操控的生物上放置1个-1/-1指示物。"
                assert t.request["abilityText"] == desc and set(t.options) == {key(target), key(source)}
                t.choose(key(target))
                check(t, name, "trigger", target, desc, False)
            else:
                assert key(source) not in t.options
                main(t, turn + 2)
                t.use("battlefield", name)
                if name == "Chronomaton":
                    check(t, name, "ability", source, "在此生物上放置1个+1/+1指示物。", True)
                else:
                    desc = "在目标生物上放置1个-1/-1指示物。"
                    assert t.request["abilityText"] == "{4}{T}：" + desc
                    assert set(t.options) == {key(target), "cancel"}
                    t.choose(key(source), reject=True)
                    t.choose(key(target))
                    check(t, name, "ability", target, desc, False)


if __name__ == "__main__":
    for seat in (1, 2):
        run(seat)
        print("PASS positive and negative counters, self, targets and mandatory triggers", seat)
