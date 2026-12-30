"""Exercise conditional destruction and lost targets through both SA seats."""
from catalog import removal_family
from counter_smoke import cast_from_hand, main
from land_smoke import table


def guard():
    script = ("Name:Doom Blade\nManaCost:1 B\nTypes:Instant\n"
              "A:SP$ Destroy | ValidTgts$ Creature.nonBlack | SpellDescription$ Destroy target nonblack creature.\n"
              "Oracle:Destroy target nonblack creature.")
    assert removal_family(script) == "消灭目标非黑色生物。"
    for old, new in [("nonBlack", "nonArtifact"), ("nonBlack", "nonBlack | ValidTgts$ Creature.nonBlack"),
                     ("Destroy |", "ChangeZone |"), ("nonblack", "black"),
                     (" | SpellDescription", " | TargetMin$ 0 | SpellDescription"),
                     (" | SpellDescription", " | SubAbility$ Extra | SpellDescription")]:
        assert not removal_family(script.replace(old, new)), new


def helix(first, bounce):
    spell = "Lightning Helix"
    other = {"Island":25, "Memnite":15, "Unsummon":20}
    with table({"Plateau":30, spell:30}, first, opponent=other) as t:
        main(t, 1)
        t.use("hand", "Plateau")
        main(t, 2)
        cast_from_hand(t, "Island")
        cast_from_hand(t, "Memnite")
        main(t, 3)
        t.use("hand", "Plateau")
        t.use("hand", spell)
        label = "对任意一个目标造成3点伤害。你获得3点生命。"
        assert t.request["abilityText"] == label
        target = next(k for k in t.options if k.startswith("card:"))
        assert set(t.options) == {target, "player:1", "player:2", "cancel"}
        t.choose(target)
        item, = t.view["stackItems"]
        assert item["description"] == label and item["targets"][0]["ownerSeat"] == 3-first
        assert t.own["life"] == 20
        if bounce:
            t.forward(lambda: t.seat != first)
            cast_from_hand(t, "Unsummon")
            t.choose(target)
        t.forward(lambda: not t.view["stackCount"])
        assert t.own["life"] == (20 if bounce else 23)
        assert t.opp["graveyard"] == (["Unsummon"] if bounce else ["Memnite"])


def removal(first, spell, victim, protected, bounce):
    # The same board tests opposite filters: a black nonartifact and a colorless artifact.
    opponent = {"Underground Sea": 20, "Typhoid Rats": 10, "Memnite": 20, "Unsummon": 10}
    with table({"Swamp": 36, spell: 24}, first, opponent=opponent) as t:
        t.use("hand", "Swamp")
        main(t, 2)
        cast_from_hand(t, "Underground Sea")
        cast_from_hand(t, protected)
        main(t, 3)
        t.use("hand", "Swamp")
        # Enough mana, no legal target. Even a forged cast must not spend mana.
        card = next(c for c in t.own["hand"] if c["name"] == spell)
        key = f"card:{card['id']}"
        assert key not in t.options
        t.choose(key, reject=True)

        main(t, 4)
        cast_from_hand(t, "Underground Sea")
        cast_from_hand(t, victim)
        main(t, 5)
        ids = {c["name"]: c["id"] for c in t.opp["battlefield"] if c["creature"]}
        target = f"card:{ids[victim]}"
        before = t.own
        t.choose(key)
        r = t.request
        assert r["kind"] == "InputSelectTargets" and r["abilityKind"] == "spell"
        label = "消灭目标非黑色生物。" if spell == "Doom Blade" else "消灭目标非神器生物。"
        assert r["abilityText"] == r["message"] == label
        assert r["sourceCardId"] == card["id"] and r["minCount"] == r["maxCount"] == 1
        assert set(t.options) == {target, "cancel"}
        t.choose(f"card:{ids[protected]}", reject=True)
        t.choose("cancel")
        assert t.own == before and not t.view["stackCount"]
        t.choose(key)
        t.choose(target, reject=True, stale=r["requestId"])
        t.choose(target)
        item, = t.view["stackItems"]
        assert item["description"] == label
        assert item["source"]["id"] == card["id"] and item["controllerSeat"] == first
        aim, = item["targets"]
        assert aim["id"] == ids[victim] and aim["ownerSeat"] == 3-first
        assert all(v["stackItems"] == [item] for v in t.frame["views"])
        assert sum(c["tapped"] for c in t.own["battlefield"]) == 2

        if bounce:
            t.forward(lambda: t.seat != first)
            before_response = t.opp["handCount"]
            cast_from_hand(t, "Unsummon")
            t.choose(target)
            assert t.view["stackCount"] == 2
            t.forward(lambda: t.view["stackCount"] == 1)
            assert all(c["id"] != ids[victim] for c in t.opp["battlefield"])
            assert t.opp["handCount"] == before_response
        t.forward(lambda: not t.view["stackCount"])
        for v in t.frame["views"]:
            caster, defender = v["players"][::1 if first == 1 else -1]
            assert caster["graveyard"] == [spell]
            assert defender["graveyard"] == (["Unsummon"] if bounce else [victim])
            assert [c["id"] for c in defender["battlefield"] if c["creature"]] == [ids[protected]]
        assert t.request["kind"] == "InputPassPriority" and t.seat == first


if __name__ == "__main__":
    guard()
    for seat in (1, 2):
        for response in (False, True):
            helix(seat, response)
            removal(seat, "Doom Blade", "Memnite", "Typhoid Rats", response)
            removal(seat, "Go for the Throat", "Typhoid Rats", "Memnite", response)
        print("PASS nonblack/nonartifact targets, cancellation, rejection, resolution and lost target", seat)
