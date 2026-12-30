"""Play static effects across both MTGB seats, including undo and target previews."""
from land_smoke import table
from catalog import safe_family, static_script


def main(t, turn):
    t.forward(lambda: t.seat == t.first and t.view["turn"] == turn and t.view["phase"] == "MAIN1"
              and t.request["kind"] == "InputPassPriority" and not t.view["stackCount"])


def permanent(player, name):
    return next(c for c in player["battlefield"] if c["name"] == name)


def moon(first):
    # Seed 819 places exactly one setter or two in the first hand depending on seat.
    pool = {"Island":30, "Fiery Islet":10, "Harbinger of the Seas":20} if first == 1 else {
        "Island":25, "Fiery Islet":10, "Harbinger of the Seas":25}
    with table(pool, first) as t:
        for turn in (1,3,5):
            main(t, turn)
            t.use("hand","Island")
        t.use("hand","Harbinger of the Seas")
        main(t, 7)
        t.use("hand","Fiery Islet")
        src = permanent(t.own, "Fiery Islet")
        assert src["hasCurrentLandState"] and src["landTypesChanged"]
        assert src["currentType"] == "Land Island" and src["basicLandTypes"] == ["Island"]
        assert src["originalType"] == "Land" and src["currentRules"] == "{T}: Add {U}."
        assert "Pay 1 life" in src["originalRules"]
        assert src == permanent(t.frame["views"][2-first]["players"][first-1], "Fiery Islet")
        t.use("battlefield","Fiery Islet")
        assert t.own["life"] == 20 and t.own["manaPool"] == [0,1,0,0,0,0]
        assert t.request["kind"] == "InputPassPriority"
        t.choose("undo-mana")
        assert src == permanent(t.own, "Fiery Islet")
        assert t.own["life"] == 20 and not any(t.own["manaPool"])


def orb(first):
    pool = {"Forest":30,"Torpor Orb":15,"Elvish Visionary":15} if first==1 else {
        "Forest":25,"Torpor Orb":15,"Elvish Visionary":20}
    with table(pool, first) as t:
        for turn in (1,3):
            main(t, turn)
            t.use("hand","Forest")
        t.use("hand","Torpor Orb")
        main(t, 5)
        size = t.own["libraryCount"]
        t.use("hand","Elvish Visionary")
        main(t, 5)
        permanent(t.own,"Elvish Visionary")
        assert t.own["libraryCount"] == size
        assert not t.view["stackItems"]


def high_noon(first):
    with table({"Mountain":23,"Plains":21,"High Noon":16},first) as t:
        for turn in (1,3,5,7,9):
            main(t,turn)
            t.use("hand", "Mountain" if turn == 1 else "Plains" if turn == 3 else
                  next(c["name"] for c in t.own["hand"] if c["land"]))
            if turn==3:
                t.use("hand","High Noon")
                main(t,turn)
            source=permanent(t.own, "High Noon") if turn>=3 else None
            if turn in (3,5,7):
                assert "card:"+str(source["id"]) not in t.options
        t.use("battlefield","High Noon")
        request=t.request
        assert request["kind"]=="InputSelectTargets" and request["abilityKind"]=="ability"
        assert request["sourceCard"]==source and "5点伤害" in request["abilityText"]
        target="player:"+str(3-first)
        assert set(t.options)=={target,"player:"+str(first),"cancel"}
        t.choose("cancel")
        assert permanent(t.own,"High Noon")==source and not t.own["graveyardCards"]
        assert not any(c["tapped"] for c in t.own["battlefield"])
        t.use("battlefield","High Noon")
        t.choose(target, reject=True, stale=request["requestId"])
        t.choose(target)
        assert t.own["graveyard"]==["High Noon"] and t.opp["life"]==20
        assert sum(c["tapped"] for c in t.own["battlefield"])==5
        for v in t.frame["views"]:
            item=v["stackItems"][0]
            assert item["kind"]=="ability" and "5点伤害" in item["description"]
            assert item["targets"][0]["id"]==3-first
        main(t,9)
        assert t.opp["life"]==15


if __name__=="__main__":
    original = ("Name:Harbinger of the Seas\nManaCost:1 U U\nTypes:Creature Merfolk Wizard\nPT:2/2\n"
                "S:Mode$ Continuous | Affected$ Land.nonBasic | AddType$ Island | Description$ Nonbasic lands are Islands.\n"
                "Oracle:Nonbasic lands are Islands.")
    assert not safe_family(original) and safe_family(static_script(original))
    assert not safe_family(static_script(original).replace("Land.nonBasic", "Land"))
    assert not safe_family(static_script(original)+"\nK:Vigilance")
    for seat in (1,2):
        moon(seat)
        orb(seat)
        high_noon(seat)
        print("PASS land conversion, ETB suppression and High Noon target/cancel",seat)
