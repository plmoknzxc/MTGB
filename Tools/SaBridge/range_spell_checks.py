"""Real hand-to-stack interaction for a homogeneous set of optional/required targets."""
from land_smoke import table, KEYS
from static_smoke import main


def check(name, spec, colors, first=1):
    from pipeline_smoke import pay
    _, low, high = spec["ops"][0]
    effect, a, b = spec["ops"][1]
    grave = effect == "Recover"
    land = "Mana Confluence"
    sample = land if spec["target"] == "Land" else "Memnite"
    zone = "graveyardCards" if grave else "battlefield"
    with table({name:12, "Memnite":19, land:29}, first, life=100) as t:
        if grave:
            for turn in (3,5):
                main(t,turn)
                t.forward(lambda:t.seat==first and t.request["kind"]=="InputSelectCardsFromList")
                t.use("hand",sample)
                t.choose("ok")
        for turn in range(7 if grave else 1, 45, 2):
            main(t,turn)
            if any(c["name"]==land for c in t.own["hand"]):
                t.use("hand",land)
            if not grave and sample != land:
                while any(c["name"]==sample for c in t.own["hand"]):
                    t.use("hand",sample)
                    main(t,turn)
            picks = [c["id"] for c in t.own[zone] if c["name"]==sample]
            if (len(picks)>=high and sum(c["name"]==land for c in t.own["battlefield"])>=len(colors)
                and any(c["name"]==name for c in t.own["hand"])):
                break
        else:
            raise AssertionError(name)
        pay(t,colors)
        selected=picks[:high]
        before=t.own
        t.use("hand",name)
        req=t.request
        assert req["kind"]=="InputSelectCardsFromList" and req["message"]==spec["trigger"], (name,req["kind"],req.get("message"))
        assert ("ok" in t.options)==(low==0)
        key=lambda obj:"card:"+str(obj)
        assert all(key(i) in t.options for i in selected), (name,t.options)
        t.choose(key(selected[0]))
        t.choose("cancel")
        assert t.own==before and t.view["stackCount"]==0
        t.use("hand",name)
        for count,obj in enumerate(selected,1):
            t.choose(key(obj))
            assert ("ok" in t.options)==(count>=low)
        t.choose("ok",reject=True,stale=req["requestId"])
        t.choose("ok")
        for view in t.frame["views"]:
            item,=view["stackItems"]
            assert item["source"]["printingKey"]==KEYS[name] and item["description"]==spec["trigger"]
            assert [dest["id"] for dest in item["targets"]]==selected
        main(t,turn)
        left={c["id"]:c for c in t.own[zone]}
        for obj in selected:
            if effect in ("Destroy","Exile","Bounce","Recover") or b<0:
                assert obj not in left
            elif effect=="Tap":
                assert left[obj]["tapped"]
            else:
                if effect in ("Pump","PutCounter"):
                    assert (left[obj]["power"],left[obj]["toughness"])==(1+a,1+b)
                for key_name,_,_ in spec["ops"][1:]:
                    if key_name in ("First Strike","Lifelink","Flying"):
                        assert key_name.upper().replace(" ","_") in left[obj]["keywords"]
        if effect in ("Recover","Bounce"):
            old={c["id"] for c in before["hand"]}
            assert sum(c["id"] not in old and c["name"]==sample for c in t.own["hand"])==high
