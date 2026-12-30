"""Run SA self-entry triggers over both seats of the MTGB wire protocol."""
from land_smoke import table
from catalog import safe_family


def check_filters():
    script = ("Name:Helper\nManaCost:1 G\nTypes:Creature Elf\nPT:1/1\n"
              "T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | "
              "Execute$ TrigDraw | TriggerDescription$ When this creature enters, draw a card.\n"
              "SVar:TrigDraw:DB$ Draw | Defined$ You | NumCards$ 1\n"
              "Oracle:When this creature enters, draw a card.")
    assert safe_family(script)
    for before, after in (("You", "Opponent"), ("NumCards$ 1", "NumCards$ 2"), ("Any", "Hand"),
                          ("Card.Self", "Creature"), ("Execute$ TrigDraw", "Execute$ TrigOther"),
                          ("Defined$ You", "Optional$ True"), ("draw a card.", "you gain 1 life."),
                          ("Creature Elf", "Creature Elf\nK:Defender")):
        assert not safe_family(script.replace(before, after)), after


def check(first, name, land, cost, text, draw=0, gain=0, mill=0):
    with table({land: 33, name: 27}, first) as t:
        for turn in range(cost):
            if turn:
                t.forward(lambda: t.seat == first and t.view["turn"] == 1 + 2*turn
                          and t.view["phase"] == "MAIN1")
            t.use("hand", land)
        before, other = t.own, t.opp
        original = t.use("hand", name)
        assert t.view["stackItems"][0]["kind"] == "spell"
        t.forward(lambda: t.view["stackItems"] and t.view["stackItems"][0]["kind"] == "trigger")
        assert t.own["life"] == 20 and t.own["libraryCount"] == before["libraryCount"]
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["controllerSeat"] == first and item["description"] == text, item
            card = item["source"]
            assert card["printingKey"] == original["printingKey"] and card["creature"]
            assert card in view["players"][first-1]["battlefield"]
            if name == "Baleful Strix":
                assert set(card["keywords"]) == {"FLYING", "DEATHTOUCH"}
        t.forward(lambda: not t.view["stackItems"])
        assert t.own["handCount"] == before["handCount"] - 1 + draw
        assert t.own["life"] == 20 + gain and t.opp["life"] == 20
        assert t.own["libraryCount"] == before["libraryCount"] - draw - mill
        assert len(t.own["graveyardCards"]) == mill
        assert t.opp == other
        print("PASS", first, name, text)


def bounce(first):
    # Remove the source in response. The trigger must keep its original identity,
    # even though the returned card has a new private hand ID.
    with table({"Plains": 33, "Spirited Companion": 27}, first,
               opponent={"Island": 33, "Unsummon": 27}) as t:
        t.use("hand", "Plains")
        t.forward(lambda: t.seat != first and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
        def use_remote(name):
            cards = t.frame["views"][2-first]["players"][2-first]["hand"]
            t.choose("card:" + str(next(c["id"] for c in cards if c["name"] == name)))
        use_remote("Island")
        t.forward(lambda: t.seat == first and t.view["turn"] == 3 and t.view["phase"] == "MAIN1")
        t.use("hand", "Plains")
        before = t.own["handCount"]
        t.use("hand", "Spirited Companion")
        t.forward(lambda: t.seat != first and t.view["stackItems"] and t.view["stackItems"][0]["kind"] == "trigger")
        trigger, = t.view["stackItems"]
        source = trigger["source"]
        use_remote("Unsummon")
        t.choose("card:" + str(source["id"]))
        for view in t.frame["views"]:
            spell, lower = view["stackItems"]
            assert lower == trigger and spell["targets"][0]["card"] == source
        t.forward(lambda: t.view["stackCount"] == 1)
        assert not any(c["creature"] for c in t.own["battlefield"])
        assert t.own["handCount"] == before
        for view in t.frame["views"]:
            remaining, = view["stackItems"]
            assert remaining["id"] == trigger["id"] and remaining["description"] == "抓一张牌。"
            assert remaining["source"]["printingKey"] == source["printingKey"]
        t.forward(lambda: not t.view["stackCount"])
        assert t.own["handCount"] == before + 1
        print("PASS trigger after source leaves", first)


if __name__ == "__main__":
    check_filters()
    for side in (1, 2):
        bounce(side)
        check(side, "Cathedral Sanctifier", "Plains", 1, "你获得3点生命。", gain=3)
        check(side, "Baleful Strix", "Underground Sea", 2, "抓一张牌。", draw=1)
        check(side, "Spirited Companion", "Plains", 2, "抓一张牌。", draw=1)
        check(side, "Armored Skaab", "Island", 3, "磨4张牌。", mill=4)
