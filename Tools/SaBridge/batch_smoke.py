"""Exercise untargeted activations in both seats and with the SA opponent."""
from land_smoke import table
from static_smoke import main, permanent

WISP = "Will-o'-the-Wisp"
GARGOYLE = "Granite Gargoyle"


def regenerate(seat):
    with table({"Swamp": 30, WISP: 30}, seat) as t:
        t.use("hand", "Swamp")
        t.use("hand", WISP)
        main(t, 1)
        key = "card:" + str(permanent(t.own, WISP)["id"])
        assert key not in t.options
        t.choose(key, reject=True)
        main(t, 3)
        t.choose(key)
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["kind"] == "ability" and not item["targets"]
            assert item["description"] == "重生此生物。" and item["source"]["name"] == WISP
        assert permanent(t.own, "Swamp")["tapped"]
        main(t, 3)
        assert key not in t.options and not permanent(t.own, WISP)["tapped"]


def respond(seat):
    with table({"Mountain": 30, "Shock": 30}, seat, opponent={"Swamp": 30, WISP: 30}, ai=True) as t:
        main(t, 3)
        t.use("hand", "Mountain")
        t.forward(lambda: t.view["turn"] == 4)
        source = permanent(t.opp, WISP)["id"]
        t.use("hand", "Shock")
        t.choose("card:" + str(source))
        t.choose("ok")
        shield, spell = t.view["stackItems"]
        assert shield["description"] == "重生此生物。" and shield["source"]["id"] == source
        assert spell["targets"][0]["id"] == source
        t.forward(lambda: not t.view["stackCount"])
        saved = permanent(t.opp, WISP)
        assert saved["id"] == source and saved["tapped"]


def temporary(seat):
    with table({"Mountain": 30, GARGOYLE: 30}, seat) as t:
        for turn in (1, 3, 5):
            main(t, turn)
            t.use("hand", "Mountain")
        t.use("hand", GARGOYLE)
        main(t, 7)
        for n in (2, 3):
            t.use("battlefield", GARGOYLE)
            assert permanent(t.own, GARGOYLE)["toughness"] == n
            assert t.view["stackItems"][0]["description"] == "直到回合结束，此生物得+0/+1。"
            main(t, 7)
            assert permanent(t.own, GARGOYLE)["toughness"] == n + 1
        main(t, 9)
        assert permanent(t.own, GARGOYLE)["toughness"] == 2


if __name__ == "__main__":
    for seat in (1, 2):
        regenerate(seat)
        respond(seat)
        temporary(seat)
        print("PASS regeneration, AI response and stacked temporary modifiers", seat)
