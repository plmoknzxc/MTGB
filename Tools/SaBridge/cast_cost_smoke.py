"""Check cast mode, target, payment and cancellation with real seat views."""
from counter_smoke import table, main, cast_from_hand


def cards(t, n):
    r = t.request
    assert r["kind"] == "InputSelectCardsFromList" and r["minCount"] == r["maxCount"] == n
    assert r["remainingCount"] == n and "ok" not in t.options and "cancel" in t.options
    opts = [o for o in r["options"] if o["id"].startswith("card:")]
    assert all(o["card"]["id"] != r["sourceCardId"] for o in opts)
    return opts


def alternative(t, also_normal=False):
    opts = t.request["options"]
    assert t.request["kind"] == "dialog"
    assert len(opts) == (3 if also_normal else 2)
    if also_normal:
        assert opts[0]["castingFace"]["id"] == t.request["sourceCardId"]
    alt = opts[-2]
    assert alt["faceKind"] == "alternative" and "替代费用" in alt["label"]
    t.choose(alt["id"])


def force(first, name, ai=False, life=20):
    with table({"Island": 30, "Thought Scour": 30}, first, life=life,
               opponent={name: 30, "Divination": 30}, ai=ai) as t:
        cast_from_hand(t, "Island")
        before = t.own["libraryCount"]
        cast_from_hand(t, "Thought Scour")
        t.choose("player:"+str(3-first))
        if not ai:
            t.forward(lambda: t.seat != first)
            original = t.frame["views"]
            for cancel in (True, False):
                cast_from_hand(t, name)
                alternative(t)
                target, = t.view["stackItems"]
                t.choose("stack:"+str(target["id"]))
                pool = cards(t, 1)
                assert all(o["card"]["name"] in (name,"Divination") for o in pool)
                pick = pool[-1]
                old = t.request["requestId"]
                t.choose("ok", reject=True)
                t.choose(pick["id"])
                assert t.request["remainingCount"] == 0 and t.opp["life"] == life
                assert t.opp["handCount"] == 7 and not t.opp["exileCards"]
                if cancel:
                    t.choose("cancel")
                    assert t.frame["views"] == original
                    t.choose(pick["id"], reject=True, stale=old)
            t.choose("ok")
            assert t.opp["exileCards"][0]["name"] == pick["card"]["name"]
            assert t.opp["handCount"] == 5 and len(t.view["stackItems"]) == 2
        t.forward(lambda: not t.view["stackItems"])
        if ai and life == 1:
            assert not t.opp["exileCards"] and t.own["libraryCount"] == before-1
            return
        assert t.own["libraryCount"] == before
        assert name in t.opp["graveyard"] and len(t.opp["exileCards"]) == 1
        assert t.opp["life"] == life - int(name == "Force of Will")
        if name == "Force of Negation":
            assert t.own["exileCards"][0]["name"] == "Thought Scour"
        else:
            assert "Thought Scour" in t.own["graveyard"]


def missing_payment(first):
    # Force of Negation cannot use its alternate cost during the caster's turn.
    with table({"Island": 20, "Thought Scour": 20, "Force of Negation": 20}, first) as t:
        cast_from_hand(t, "Island")
        cast_from_hand(t, "Thought Scour")
        t.choose("player:"+str(3-first))
        assert t.seat == first
        forces = [c for c in t.own["hand"] if c["name"] == "Force of Negation"]
        assert len(forces) >= 2
        t.choose("card:"+str(forces[0]["id"]), reject=True)
    with table({"Mountain": 36, "Fireblast": 24}, first) as t:
        cast_from_hand(t, "Mountain")
        spell = next(c for c in t.own["hand"] if c["name"] == "Fireblast")
        t.choose("card:"+str(spell["id"]), reject=True)


def counter_war(first):
    with table({"Island": 20, "Thought Scour": 20, "Force of Will": 20}, first,
               opponent={"Force of Will": 60}, ai=True) as t:
        cast_from_hand(t, "Island")
        cast_from_hand(t, "Thought Scour")
        t.choose("player:"+str(3-first))
        t.forward(lambda: len(t.view["stackItems"]) >= 2)
        counter, original = t.view["stackItems"]
        assert t.opp["life"] == 19
        cast_from_hand(t, "Force of Will")
        alternative(t)
        t.choose("stack:"+str(counter["id"]))
        t.choose(cards(t, 1)[0]["id"])
        t.choose("ok")
        t.forward(lambda: not t.view["stackItems"])
        assert t.opp["life"] == 18 and t.own["life"] == 19
        assert "Thought Scour" in t.own["graveyard"]


def two(first, spell, normal=False):
    turns = 6 if normal else 2
    with table({"Mountain": 36, spell: 24}, first) as t:
        for i in range(turns):
            main(t, i*2+1)
            cast_from_hand(t, "Mountain")
        before = t.own
        cast_from_hand(t, spell)
        if spell == "Fireblast":
            if normal:
                alternative(t, also_normal=True)
                t.choose("cancel")
                cast_from_hand(t, spell)
                t.choose("choice:0")
            else:
                alternative(t)
            t.choose("player:"+str(3-first))
        if not normal:
            a, b = cards(t, 2)[-2:]
            t.choose(a["id"])
            t.choose("ok", reject=True)
            t.choose(a["id"])
            assert t.request["selectedCount"] == 0
            t.choose(b["id"])
            t.choose(a["id"])
            assert t.own == before
            t.choose("ok")
            assert len(t.own["graveyard"]) == 2
        t.forward(lambda: not t.view["stackItems"])
        if spell == "Fireblast":
            assert t.opp["life"] == 16 and len(t.own["battlefield"]) == (6 if normal else 0)
            assert all(c["tapped"] for c in t.own["battlefield"])
        else:
            assert t.own["libraryCount"] == before["libraryCount"] - 3
            assert t.own["handCount"] == before["handCount"]


def breach(first, spell):
    from collections import Counter
    from static_smoke import main as empty_main

    bolt, rites = "Lightning Bolt", "Village Rites"
    order = ["Mountain", bolt, "Swamp", "Memnite", rites, "Mountain", bolt,
             "Swamp", "Memnite", "Underworld Breach"] + ["Swamp"] * 50
    with table(Counter(order), first, main_order=order) as t:
        enemy = f"player:{3-first}"
        t.use("hand", "Mountain")
        t.use("hand", bolt)
        t.choose(enemy)
        empty_main(t, 3)
        t.use("hand", "Swamp")
        t.use("hand", "Memnite")
        empty_main(t, 3)
        t.use("hand", rites)
        t.choose(cards(t, 1)[0]["id"])
        t.choose("ok")
        empty_main(t, 5)
        t.use("hand", "Mountain")
        t.use("hand", bolt)
        t.choose(enemy)
        empty_main(t, 7)
        t.use("hand", "Swamp")
        t.use("hand", "Memnite")
        empty_main(t, 7)
        t.use("hand", "Underworld Breach")
        empty_main(t, 7)
        before = t.own
        source = next(c for c in before["graveyardCards"] if c["name"] == spell)
        for retry in (True, False):
            assert t.own == before
            t.choose(f"card:{source['id']}")
            if spell == bolt:
                assert t.request["kind"] == "InputSelectTargets"
                assert t.request["sourceCardId"] == source["id"]
                t.choose(enemy)
                t.choose("ok")
            exile = cards(t, 3)
            assert len(exile) == 3 and t.request["sourceCardId"] == source["id"]
            for option in exile:
                t.choose(option["id"])
            if spell == rites:
                t.choose("ok")
                victim, = cards(t, 1)
                assert victim["card"]["name"] == "Memnite"
                t.choose(victim["id"])
            assert t.own == before
            t.choose("cancel" if retry else "ok")
        empty_main(t, 7)
        assert len(t.own["exileCards"]) == 3
        assert t.opp["life"] == (11 if spell == bolt else 14)
        assert t.own["handCount"] == before["handCount"] + (2 if spell == rites else 0)


if __name__ == "__main__":
    for first in (1,2):
        breach(first, "Lightning Bolt")
        breach(first, "Village Rites")
        force(first,"Force of Negation")
        force(first,"Force of Will")
        force(first,"Force of Will",True)
        force(first,"Force of Will",True,1)
        missing_payment(first)
        counter_war(first)
        two(first,"Fireblast")
        two(first,"Fireblast",True)
        two(first,"Cathartic Reunion")
    print("Verified two-seat alternate casts, cancellation, AI and additional costs")
