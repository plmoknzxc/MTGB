"""Check X and energy prompts via the normal two-seat match session."""
from catalog import safe_family
from land_smoke import table
from static_smoke import main, permanent


def numeric(t, maximum, cancel):
    assert t.request["kind"] == "dialog", t.request
    expected = {"choice:"+str(n): str(n) for n in range(maximum+1)}
    if cancel:
        expected["cancel"] = "取消"
    assert t.options == expected, (t.options, expected)
    t.choose("choice:"+str(maximum+1), reject=True)


def cast(first, spell, land, x):
    with table({land:30, "Torpor Orb":15, spell:15} if first == 1 else
               {land:25, "Torpor Orb":15, spell:20}, first) as t:
        for turn in (1,3,5,7):
            main(t, turn)
            t.use("hand", land)
            if turn == 3:
                t.use("hand", "Torpor Orb")
                main(t, turn)
        orb = permanent(t.own, "Torpor Orb")
        before = t.own
        card = t.use("hand", spell)
        assert t.request["sourceCard"] == card and "X" in t.request["message"]
        n = 2 if spell == "Wrath of the Skies" else 3
        numeric(t, n, True)
        old = t.request["requestId"]
        t.choose("cancel")
        assert t.own == before and not t.view["stackItems"]
        t.use("hand", spell)
        option = "choice:"+str(x)
        t.choose(option, reject=True, stale=old)
        t.choose(option)
        if spell == "Prismatic Ending":
            target = "card:"+str(orb["id"])
            assert t.request["kind"] == "InputSelectTargets"
            assert set(t.options) == {target,"cancel"}, t.options
            assert t.own == before
            t.choose("cancel")
            assert t.own == before
            t.use("hand", spell)
            t.choose(option)
            t.choose(target)
        elif spell == "Blaze":
            assert set(t.options) == {"player:1","player:2","cancel"}
            t.choose("player:"+str(3-first))
        for view in t.frame["views"]:
            item = view["stackItems"][0]
            assert item["hasXValue"] and item["xValue"] == x
            assert item["source"]["printingKey"] == card["printingKey"]
            assert item["source"]["manaCost"].startswith("{X}")
        assert sum(c["tapped"] for c in t.own["battlefield"]) == 4-n+x
        if spell == "Wrath of the Skies" and x:
            t.forward(lambda: t.request["kind"] == "dialog")
            assert t.seat == first and "能量" in t.request["message"]
            numeric(t,x,False)
            t.choose("cancel",reject=True)
            t.choose("choice:"+str(x))
        main(t,7)
        if spell == "Wrath of the Skies":
            assert ("Torpor Orb" in t.own["graveyard"]) == (x>=2)
            assert not t.own["counters"]
        elif spell == "Blaze":
            assert t.opp["life"] == 20-x
        else:
            assert t.own["exileCount"] == int(land=="Tundra" and x>0)


if __name__ == "__main__":
    blaze = ("Name:Blaze\nManaCost:X R\nTypes:Sorcery\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ X"
             " | SpellDescription$ CARDNAME deals X damage to any target.\nSVar:X:Count$xPaid\n"
             "Oracle:Blaze deals X damage to any target.")
    assert safe_family(blaze)
    assert not safe_family(blaze.replace("NumDmg$ X", "NumDmg$ 4"))
    assert not safe_family(blaze.replace("Any", "Any | TargetMax$ X"))
    assert not safe_family(blaze + "\nK:Replicate:1")
    for seat in (1,2):
        cast(seat,"Wrath of the Skies","Plains",0)
        cast(seat,"Wrath of the Skies","Plains",2)
        cast(seat,"Prismatic Ending","Tundra",1)
        cast(seat,"Prismatic Ending","Plains",2)
        cast(seat,"Blaze","Mountain",3)
        print("PASS X, targets, converge, energy, cancel, stale and overflow",seat)
