"""Two-seat Atlas cases needing a specific chapter target or Adventure face."""
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main, permanent
from wave_protocol import _resolve


LAND = "Mana Confluence"
DOCTOR = "Universal Automaton"  # Changeling counts both in the library and in play.
CARDS = {
    "Awaken the Honored Dead": ("BGU", "Memnite"),
    "The Day of the Doctor": ("GGGRW", "Mox Amber"),
    "Cruel Somnophage": ("GU", None),
    "Twice Upon a Time": ("GGU", DOCTOR),
}


def _resolve_item(t, name, face, origin="Hand", target=None):
    for seat in (1, 2):
        assert t.seat == seat and t.request["kind"] == "InputPassPriority", t.options
        for view in t.frame["views"]:
            item, = view["stackItems"]
            source = item["source"]
            assert (source["name"], source["printingKey"]) == (face, KEYS[name])
            assert item["controllerSeat"] == 1
            if origin == "Battlefield":
                assert item["kind"] == "trigger"
                assert source["id"] == permanent(view["players"][0], name)["id"]
            else:
                assert item["kind"] == "spell" and item["castFrom"] == origin
            targets = [(o["kind"], o["id"]) for o in item["targets"]]
            assert targets == ([target] if target else []), targets
        t.choose("ok")


def _settled(t):
    assert t.request["kind"] == "InputPassPriority" and t.seat == 1
    assert all(not v["stackCount"] for v in t.frame["views"])


def _saga(t, name, helper):
    _resolve_item(t, name, name)
    before = t.own["libraryCount"]
    target = None
    if helper == "Memnite":
        victim = permanent(t.own, helper)["id"]
        assert t.request["kind"] == "InputSelectTargets"
        assert {f"card:{victim}", f"card:{permanent(t.own, name)['id']}"} == set(t.options)
        t.choose(f"card:{victim}")
        target = ("card", victim)
    _resolve_item(t, name, name, "Battlefield", target)
    if helper == "Mox Amber" and t.request["kind"] == "OrderCards":
        # Some workers ask for the order of the nonlegendary cards put back.
        rows = list(t.request["options"])
        for option in rows:
            assert option["card"]["name"] in (LAND, name)
            t.choose(option["id"])
        t.choose("confirm-cards")
    _settled(t)
    for view in t.frame["views"]:
        player = view["players"][0]
        assert permanent(player, name)["printingKey"] == KEYS[name]
        if helper == "Memnite":
            assert all(c["id"] != victim for c in player["battlefield"])
            destroyed, = player["graveyardCards"]
            assert destroyed["printingKey"] == KEYS[helper]
        else:
            found, = player["exileCards"]
            assert found["printingKey"] == KEYS[helper]
            assert player["libraryCount"] == before - 1
    if helper == "Mox Amber":
        t.use("exileCards", helper)
        _resolve_item(t, helper, helper, "Exile")
        _settled(t)
        for view in t.frame["views"]:
            player = view["players"][0]
            assert not player["exileCards"] and permanent(player, helper)["printingKey"] == KEYS[helper]


def _adventure(t, name, face, helper):
    assert t.request["kind"] == "dialog" and set(t.options) == {"choice:1", "cancel"}
    t.choose("choice:1")
    mill = helper is None
    if mill:
        before = t.opp
        t.choose("player:2")
        t.choose("ok")
    else:
        before = t.own
    _resolve_item(t, name, face, target=("player", 2) if mill else None)
    if not mill:
        assert t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList"
        choices = [o for o in t.request["options"] if o["id"].startswith("card:")]
        assert choices and all(o["card"]["printingKey"] == KEYS[DOCTOR] for o in choices)
        t.choose(choices[0]["id"])
        t.choose("confirm-cards")
        assert sum(c["name"] == DOCTOR for c in t.own["hand"]) == 2
    _settled(t)
    for view in t.frame["views"]:
        player, opponent = view["players"]
        card, = player["exileCards"]
        assert (card["name"], card["printingKey"]) == (name, KEYS[name])
        if mill:
            assert opponent["libraryCount"] == before["libraryCount"] - 4
            assert len(opponent["graveyardCards"]) == len(before["graveyardCards"]) + 4
            assert all(c["name"] == "Memnite" for c in opponent["graveyardCards"])
        else:
            assert player["libraryCount"] == before["libraryCount"] - 1
            assert player["handCount"] == before["handCount"] + 1
    if mill:
        main(t, 5)
        pay(t, "GB")
    else:
        for turn in (7, 9, 11):
            main(t, turn)
            t.use("hand", LAND)
            if turn == 7:
                for _ in range(2):
                    pay(t, "G")
                    _resolve(t, DOCTOR, t.use("hand", DOCTOR))
        pay(t, "GGGGUU")
    t.use("exileCards", name)
    _resolve_item(t, name, name, "Exile")
    _settled(t)
    for view in t.frame["views"]:
        player, opponent = view["players"]
        if mill:
            creature = permanent(player, name)
            count = sum(c["creature"] for p in view["players"] for c in p["graveyardCards"])
            assert not player["exileCards"] and count >= 4
            assert (creature["power"], creature["toughness"]) == (count, count)
        else:
            exiled, = player["exileCards"]
            assert exiled["printingKey"] == KEYS[name] and exiled["id"] != card["id"]
    if not mill:
        t.forward(lambda: t.view["turn"] != 11)
        for view in t.frame["views"]:
            assert (view["turn"], view["turnSeat"]) == (12, 1)


def check(name, row):
    colors, helper = CARDS[name]
    pool = {name: 12, helper: 12, LAND: 36} if helper else {name: 12, LAND: 48}
    with table(pool, 1, life=50, opponent=None if helper else {"Memnite": 60}) as t:
        if helper == "Memnite":
            _resolve(t, helper, t.use("hand", helper))
        for i in range(len(colors)):
            main(t, 1 + i * 2)
            t.use("hand", LAND)
        pay(t, colors)
        played = t.use("hand", name)
        assert played["printingKey"] == KEYS[name]
        if row["category"] == "saga":
            _saga(t, name, helper)
        else:
            _adventure(t, name, row["faces"][1], helper)
