"""Replay the additional costs, private library search and public reveals from both seats."""
from equipment_smoke import key
from land_smoke import table
from static_smoke import main, permanent
from evasion_smoke import play_other
from pipeline_smoke import pay

LAND = "Mana Confluence"

def lands(t,count):
    for turn in range(1,2*count,2):
        main(t,turn)
        t.use("hand",LAND)
    main(t,turn)
    return turn

def search_cast(name, first, count, picks, answers, seed=819, restricted=False):
    """Resolve the nested spell and resume the same Rampant Growth search once."""
    import json

    growth = "Rampant Growth"
    limit = "Rule of Law"
    pool = {name: 12, growth: 12, "Forest": 36}
    if picks > 1:
        pool = {name: 6, growth: 6, "Forest": 48}
    if restricted:
        pool = {name: 5, growth: 8, "Forest": 26, "Plains": 13, limit: 8}
    with table(pool, first, seed=seed) as t:
        for turn in range(1, 2 * count, 2):
            main(t, turn)
            hand = {c["name"] for c in t.own["hand"]}
            white = any(c["name"] == "Plains" for c in t.own["battlefield"])
            t.use("hand", "Plains" if "Plains" in hand and (not white or "Forest" not in hand) else "Forest")
            if restricted and turn == 5:
                t.use("hand", limit)
                main(t, turn)
                assert permanent(t.own, limit)
        size = t.own["libraryCount"]
        t.use("hand", growth)
        t.forward(lambda: t.request.get("selectionPurpose") == "librarySearch")
        assert t.seat == first and not t.view["stackCount"]
        if not restricted:
            assert "跨冰河亚龙" in t.request["message"], (first, count, t.request["message"])
            private = json.dumps(t.frame["views"][2 - first], ensure_ascii=False)
            assert name not in private and "跨冰河亚龙" not in private
            offered = [o for o in t.request["options"] if o["id"].startswith("card:")]
            assert len(offered) >= max(1, picks) and len(offered) == t.request["maxCount"]
            assert all(o["card"]["name"] == name and o["card"]["zone"] == "Library"
                       and o["card"]["ownerSeat"] == first for o in offered)
            for option in offered[:picks]:
                t.choose(option["id"])
            t.choose("ok")
            for decision in answers:
                assert t.seat == first and t.request["kind"] == "InputConfirm", (first, count, decision, t.request["message"])
                assert "跨冰河亚龙" in t.request["message"] and "{5}{G}{G}" in t.request["message"]
                t.choose(decision)
        # Neither passing nor being unable to pay may spend mana or lose the search.
        paid = answers.count("yes")
        assert t.seat == first and t.request.get("selectionPurpose") == "librarySearch"
        assert "基本地" in t.request["message"] and t.request["maxCount"] == 1, t.request["message"]
        options = [o for o in t.request["options"] if o["id"].startswith("card:")]
        assert options and all(o["card"]["name"] in ("Forest", "Plains") for o in options)
        assert t.own["libraryCount"] == size - paid
        assert sum(c["tapped"] for c in t.own["battlefield"]) == 2 + 7 * paid
        for view in t.frame["views"]:
            assert view["stack"] == ["跨冰河亚龙"] * paid
        t.choose(options[0]["id"])
        t.choose("ok")
        main(t, turn)
        assert t.own["libraryCount"] == size - paid - 1
        assert len(t.own["battlefield"]) == count + 1 + paid + int(restricted)
        assert sum(c["tapped"] for c in t.own["battlefield"]) == 3 + 7 * paid
        for view in t.frame["views"]:
            wurms = [c for c in view["players"][first - 1]["battlefield"] if c["name"] == name]
            assert len(wurms) == paid and all((c["power"], c["toughness"]) == (9, 5) for c in wurms)


def check(name,spec,colors):
    target=spec["target"]
    if target=="Powder":
        with table({name:60},1,opening=True) as t:
            assert "浆液粉末" in t.request["message"]
            t.choose("yes")
            assert t.own["exileCount"]==7
            t.choose("no")
            t.choose("again")
            t.choose("keep")
            t.choose("yes")
            assert t.request["kind"]=="InputLondonMulligan"
            t.choose(key(t.own["hand"][0]))
            t.choose("ok")
            assert t.own["exileCount"]==13 and len(t.own["hand"])==6
            t.choose("no")
            t.choose("keep")
            main(t,1)
            assert len(t.own["hand"])==6
        return
    if target=="MiracleSquad":
        with table({name:30,"Plains":30},1,life=60) as t:
            for turn in range(1,32,2):
                t.forward(lambda:t.seat==1 and (t.view["phase"]=="MAIN1" and t.view["turn"]==turn or "yes" in t.options))
                if "yes" in t.options:
                    assert "奇迹" in t.request["message"]
                    if len(t.own["battlefield"])>=4:break
                    t.choose("no")
                main(t,turn)
                if any(c["name"]=="Plains" for c in t.own["hand"]):
                    t.use("hand","Plains")
            assert "奇迹" in t.request["message"]
            t.choose("yes")
            assert t.seat==2 and t.request["previewCards"][0]["name"]==name
            t.choose("confirm-cards")
            t.forward(lambda:"yes" in t.options)
            t.choose("yes")
            assert "小队" in t.request["message"]
            t.choose("choice:1")
            main(t,turn)
            assert sum(c["name"]==name for c in t.own["battlefield"])==2
        return
    if target=="Ripple":
        with table({name:30,"Plains":30},1) as t:
            for turn in (1,3,5):
                main(t,turn)
                t.use("hand","Plains")
            t.use("hand",name)
            t.forward(lambda:"yes" in t.options)
            assert "涟波" in t.request["message"]
            t.choose("yes")
            assert t.seat==2 and len(t.request["previewCards"])==4
            t.choose("confirm-cards")
            assert "涟波" in t.request["message"]
            t.choose(next(k for k in t.options if k.startswith("card:")))
            t.choose("ok")
            assert t.request["kind"]=="OrderCards"
            for k in list(t.options):
                if k.startswith("card:"):t.choose(k)
            t.choose("confirm-cards")
            t.forward(lambda:"yes" in t.options)
            t.choose("no")
            main(t,5)
            assert sum(c["name"]==name for c in t.own["battlefield"])==2
        return
    if target=="SearchCast":
        search_cast(name, 1, 9, 1, ["yes"])
        search_cast(name, 2, 9, 1, ["yes"], seed=3)
        search_cast(name, 1, 9, 0, [])
        search_cast(name, 1, 9, 1, ["no"])
        search_cast(name, 1, 8, 1, [])  # only six mana left
        search_cast(name, 1, 9, 2, ["yes"])
        search_cast(name, 1, 16, 2, ["yes", "yes"])
        search_cast(name, 2, 9, 0, [], restricted=True)
        return
    with table({name:20,LAND:40},1,life=60) as t:
        if target=="DeckZero":
            t.use("hand",name)
            main(t,1)
            for i,color in enumerate("WUBRG"):
                t.use("battlefield",name)
                t.color(color)
                assert t.own["manaPool"]==[int(k==i) for k in range(6)]
                t.choose("undo-mana")
            return
        turn=lands(t,5)
        if target=="Splice":
            t.use("hand",name)
            assert "通联古咒" in t.request["message"]
            t.choose("cancel")
            pay(t,"RRRR")
            card=t.use("hand",name)
            other=next(c for c in t.own["hand"] if c["name"]==name and c!=card)
            t.choose(key(other))
            t.choose("ok")
            assert t.seat==2 and key(other) not in t.options
            t.choose("confirm-cards")
            main(t,turn)
            assert t.own["manaPool"]==[0,0,0,6,0,0]
            assert any(c["id"]==other["id"] for c in t.own["hand"])
            return
        behold=target=="Behold"
        pay(t,colors)
        card=t.use("hand",name)
        t.choose("choice:0" if behold else "choice:1")
        other=next(c for c in t.own["hand"] if c["name"]==name and c!=card)
        t.choose(key(other))
        t.choose("ok")
        if behold:
            assert t.seat==2
            t.choose("confirm-cards")
        main(t,turn)
        assert any(c["id"]==other["id"] for c in t.own["hand"])==behold
        assert permanent(t.own,name)["power"]==(2 if behold else 5)
        main(t,turn+2)
        if behold:
            assert key(permanent(t.own,name)) not in t.options
        pay(t,colors+["G","G"])
        t.use("hand",name)
        t.choose("choice:1" if behold else "choice:0")
        if behold:
            main(t,turn+2)
            assert sum(c["name"]==name for c in t.own["battlefield"])==2
        else:
            assert t.view["stackCount"]==1
