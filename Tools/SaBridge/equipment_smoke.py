"""Exercise the existing two-way public attachment links and stack targets."""
from counter_smoke import cast_from_hand, main
from land_smoke import table
from pump_smoke import resolve


def key(card):
    return "card:" + str(card["id"])


def check_links(t, equipment, pair, hosts):
    for view in t.frame["views"]:
        field = {c["id"]: c for c in view["players"][t.first - 1]["battlefield"]}
        for item, host in zip(equipment, hosts):
            gear = field[item["id"]]
            assert gear.get("attachedToKind") == ("card" if host else None)
            assert gear.get("attachedToId") == (host["id"] if host else None)
        for creature in pair:
            c = field[creature["id"]]
            expected = {item["id"] for item, host in zip(equipment, hosts) if creature == host}
            assert set(c.get("attachedByIds", [])) == expected
            assert c["power"] == len(expected) and c["toughness"] == 2
            if expected:
                assert c["hasStatBaseline"] and c["basePower"] == 0


def equip(t, gear, pair, host):
    t.choose(key(gear))
    assert t.request["kind"] == "InputSelectTargets" and t.request["sourceCardId"] == gear["id"]
    assert t.request["abilityText"] == "佩带{0}：将此武具附着于目标由你操控的生物。"
    assert set(t.options) == {key(c) for c in pair} | {"cancel"}
    t.choose(key(host))
    for view in t.frame["views"]:
        item, = view["stackItems"]
        target, = item["targets"]
        assert item["kind"] == "ability" and item["source"]["id"] == gear["id"]
        assert target["kind"] == "card" and target["id"] == host["id"]
        assert item["description"] == "将此武具附着于目标由你操控的生物。"
    assert key(gear) not in t.options


def move(first):
    with table({"Plains": 20, "Ornithopter": 24, "Shuko": 16}, first,
               opponent={"Island": 30, "Unsummon": 30}) as t:
        t.use("hand", "Plains")
        for name in ("Ornithopter", "Ornithopter", "Shuko"):
            t.use("hand", name)
            resolve(t)
        pair = [c for c in t.own["battlefield"] if c["name"] == "Ornithopter"]
        a, b = pair
        tool = next(c for c in t.own["battlefield"] if c["name"] == "Shuko")
        t.choose(key(tool))
        old = t.request["requestId"]
        t.choose(key(tool), reject=True)
        t.choose("cancel")
        check_links(t, [tool], pair, [None])
        equip(t, tool, pair, b)
        check_links(t, [tool], pair, [None])
        resolve(t)
        check_links(t, [tool], pair, [b])
        t.choose(key(tool))
        t.choose(key(a), stale=old, reject=True)
        t.choose("cancel")
        equip(t, tool, pair, a)
        check_links(t, [tool], pair, [b])
        resolve(t)
        check_links(t, [tool], pair, [a])
        main(t, 2)
        assert key(tool) not in t.options
        cast_from_hand(t, "Island")
        main(t, 3)
        t.use("hand", "Shuko")
        resolve(t)
        tools = [c for c in t.own["battlefield"] if c["name"] == "Shuko"]
        equip(t, next(c for c in tools if c["id"] != tool["id"]), pair, a)
        resolve(t)
        check_links(t, tools, pair, [a, a])
        t.choose("ok")
        cast_from_hand(t, "Unsummon")
        t.choose(key(a))
        resolve(t)
        check_links(t, tools, [b], [None, None])
        for view in t.frame["views"]:
            assert all(c["id"] != a["id"] for c in view["players"][first-1]["battlefield"])


if __name__ == "__main__":
    for seat in (1, 2):
        move(seat)
        print("PASS equip, retarget, multiple attachments and host leaving", seat)
