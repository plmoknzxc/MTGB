"""Exercise the existing private scry/surveil UI protocol on both seats."""
from catalog import safe_family
from land_smoke import table


def check_filters():
    script = ("Name:Test\nManaCost:U\nTypes:Instant\n"
              "A:SP$ Surveil | Amount$ 1 | SubAbility$ DBDraw | SpellDescription$ Surveil 1.\n"
              "SVar:DBDraw:DB$ Draw | Defined$ You | NumCards$ 1 | SpellDescription$ Draw a card.\n"
              "Oracle:Surveil 1.\\nDraw a card.")
    assert safe_family(script)
    for old, new in (("Amount$ 1", "Amount$ 2"), ("Defined$ You", "Defined$ Opponent"),
                     ("NumCards$ 1", "NumCards$ 2"), ("Oracle:Surveil", "Oracle:Scry")):
        assert not safe_family(script.replace(old, new))


def private(t):
    for i, view in enumerate(t.frame["views"], 1):
        for p in view["players"]:
            if p["seat"] != i:
                assert not p.get("libraryCards") and not p.get("libraryTop")
            assert not p.get("reviewLibrary")
            assert not any(c["publicInfo"] for c in p["libraryCards"])


def arrange(t, kind, count):
    t.forward(lambda: t.request["kind"] == kind)
    private(t)
    assert t.seat == t.first and not t.own["libraryCards"]
    r = t.request
    assert r["remainingCount"] == r["maxCount"] == r["minCount"] == count and not r["selectedCount"]
    assert not r["previewCards"] and len(r["options"]) == 2*count
    result = []
    for a,b in zip(r["options"][::2], r["options"][1::2]):
        c = a["card"]
        assert c == b["card"] and c["zone"] == "Library" and c["ownerSeat"] == t.first
        assert a["id"] == "scry-top:"+str(c["id"]) and b["id"] == "scry-bottom:"+str(c["id"])
        result.append(str(c["id"]))
    assert len(set(result)) == count
    t.choose("scry-top:"+str(t.own["hand"][0]["id"]), reject=True)
    t.choose("confirm-scry", reject=True)
    return result


def order(first):
    with table({"Island":30,"Preordain":30}, first) as t:
        t.use("hand", "Island")
        t.use("hand", "Preordain")
        a,b = arrange(t, "Scry", 2)
        previous = t.request["requestId"]
        t.choose("scry-top:"+a)
        assert t.request["previewCards"][0]["selection"] == "牌库顶 · 1"
        assert t.request["remainingCount"] == t.request["selectedCount"] == 1
        t.choose("scry-bottom:"+a, reject=True)
        t.choose("scry-bottom:"+b, reject=True, stale=previous)
        t.choose("reset-scry")
        assert arrange(t, "Scry", 2) == [a,b]
        for i,key in enumerate((b,a),1):
            t.choose("scry-bottom:"+key)
            assert t.request["previewCards"][-1]["selection"] == f"牌库底 · {i}"
            private(t)
        assert set(t.options) == {"confirm-scry","reset-scry"}
        before = t.own["libraryCount"]
        t.choose("confirm-scry")
        private(t)
        assert t.own["libraryCount"] == before-1
        assert [(k["position"],str(k["card"]["id"])) for k in t.own["libraryCards"]] == [
            (before-2,b),(before-1,a)]


def surveil_and_draw(first):
    with table({"Island":32, "Curate":28}, first) as t:
        t.use("hand","Island")
        t.forward(lambda: t.view["turn"] == 3 and t.view["phase"]=="MAIN1" and t.seat==first)
        t.use("hand","Island")
        spell = t.use("hand","Curate")
        a,b = arrange(t,"Surveil",2)
        original = {str(o["card"]["id"]): o["card"]["printingKey"] for o in t.request["options"]}
        hand = {c["id"] for c in t.own["hand"]}
        t.choose("scry-top:"+b)
        t.choose("scry-bottom:"+a)
        assert [c["selection"] for c in t.request["previewCards"]] == ["牌库顶 · 1","坟墓场 · 1"]
        private(t)
        t.choose("confirm-scry")
        private(t)
        drawn, = [c for c in t.own["hand"] if c["id"] not in hand]
        assert drawn["printingKey"] == original[b]
        assert [c["printingKey"] for c in t.own["graveyardCards"]] == [original[a],spell["printingKey"]]
        assert t.own["graveyard"][-1] == "Curate" and not t.own["libraryCards"]


def single(first):
    for name, kind, label in [("Meticulous Archive","Surveil","刺探1。"),("Temple of Mystery","Scry","占卜1。")]:
        for side in ["top","bottom"]:
            with table({name:60},first) as t:
                t.use("hand",name)
                assert t.own["battlefield"][0]["tapped"]
                item, = t.view["stackItems"]
                assert item["kind"] == "trigger" and item["description"] == label
                key, = arrange(t,kind,1)
                t.choose(f"scry-{side}:"+key)
                assert t.request["kind"] == "InputPassPriority"
                private(t)
                if kind == "Surveil" and side == "bottom":
                    assert t.own["graveyard"] == [name] and not t.own["libraryCards"]
                else:
                    position, = t.own["libraryCards"]
                    assert position["position"] == (1 if side=="top" else t.own["libraryCount"])
                    assert str(position["card"]["id"]) == key


def fetch(first):
    with table({"Flooded Strand":26, "Meticulous Archive":22, "Island":12}, first) as t:
        t.use("hand","Flooded Strand")
        t.use("battlefield","Flooded Strand")
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        option = next(o for o in t.request["options"] if o.get("card",{}).get("name")=="Meticulous Archive")
        t.choose(option["id"])
        t.choose("ok")
        key, = arrange(t,"Surveil",1)
        t.choose("scry-top:"+key)
        private(t)
        assert t.own["libraryCards"][0]["position"] == 1
        t.forward(lambda: t.view["turn"] == 3 and t.view["phase"]=="MAIN1" and t.seat == first)
        assert not t.own["libraryCards"]


def shuffle(first):
    with table({"Temple of Mystery":30, "Flooded Strand":30}, first) as t:
        t.use("hand","Temple of Mystery")
        key, = arrange(t,"Scry",1)
        t.choose("scry-bottom:"+key)
        t.forward(lambda: t.view["turn"]==3 and t.view["phase"]=="MAIN1" and t.seat==first)
        assert t.own["libraryCards"][0]["position"] == t.own["libraryCount"]
        t.use("hand","Flooded Strand")
        t.use("battlefield","Flooded Strand")
        t.forward(lambda: not t.view["stackCount"])
        assert not t.own["libraryCards"]


def scry_then_treasure(first):
    """Scry suspends token creation with a different spell underneath."""
    from single166_checks import held, play, permanent, target, seen
    from pipeline_smoke import pay
    name="Greedy Freebooter"
    land="Mana Confluence"
    lower="Bone Saw"
    response="Hornet Sting"
    with table({land:30,name:10,lower:10,response:10},first) as t:
        def quiet():
            return t.seat==first and t.request["kind"]=="InputPassPriority" and not t.view["stackCount"]
        for i in range(12):
            t.forward(lambda:quiet() and t.view["turn"]==i*2+1 and t.view["phase"]=="MAIN1")
            if held(t,first,land):play(t,first,land)
            if all(held(t,first,n) for n in (name,lower,response)) and len(t.own['battlefield'])>=2:break
            t.choose("ok")
        else:raise AssertionError("setup")
        pay(t,"B")
        play(t,first,name)
        t.forward(quiet)
        aim=target(permanent(t.own,name))
        pay(t,"G")
        play(t,first,lower)
        seen(t,lower,"spell")
        play(t,first,response)
        t.choose(aim)
        card,=arrange(t,"Scry",1)
        t.choose("scry-bottom:"+card)
        private(t)
        seen(t,lower,"spell")
        token,=[c for c in t.own["battlefield"] if c.get("token")]
        assert token["name"]=="Treasure Token",token["name"]
        t.forward(quiet)
        assert permanent(t.own,lower)


def ai(first):
    with table({"Island":60},first,opponent={"Temple of Mystery":60},ai=True) as t:
        t.forward(lambda: t.view["turn"]==3)
        assert t.opp["battlefield"][0]["name"]=="Temple of Mystery"
        private(t)
        assert not t.opp["libraryCards"]


if __name__ == "__main__":
    check_filters()
    for seat in (1,2):
        for case in (order, surveil_and_draw, single, fetch, shuffle, ai, scry_then_treasure):
            case(seat)
            print("PASS",case.__name__,seat)
