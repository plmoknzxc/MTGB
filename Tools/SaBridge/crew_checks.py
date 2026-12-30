"""Vehicle actions on real games. Exercise both mana and crew on mixed sources."""
from equipment_smoke import key
from land_smoke import KEYS, table
from static_smoke import main, permanent


def check_vehicle(name, spec, colors):
    from pipeline_smoke import pay

    if spec["cycle"]:
        with table({name:12,"Mana Confluence":48},1) as t:
            for turn in [1,3]:
                main(t,turn)
                t.use("hand","Mana Confluence")
            pay(t, "R" if spec["cycle"]=="R" else "GG")
            count=len(t.own["hand"])
            t.use("hand",name)
            t.choose(next(k for k,v in t.options.items() if "弃掉" in v))
            assert len(t.own["hand"])==count-1 and t.own["graveyard"]==[name]
            assert t.view["stackItems"][0]["description"]=="抓一张牌。"
            assert t.view["stackItems"][0]["source"]["zone"]=="Hand"
            main(t,3)
            assert len(t.own["hand"])==count

    with table({name:10,"Gigantosaurus":18,"Mana Confluence":32},1,life=40) as t:
        for i in range(max(6,len(colors))):
            turn=2*i+1
            main(t,turn)
            t.use("hand","Mana Confluence")
            if i==4:
                pay(t,"GGGGG")
                t.use("hand","Gigantosaurus")
        pay(t,colors)
        t.use("hand",name)
        if spec["cycle"]:
            assert "弃掉" in t.options["choice:1"]
            t.choose("choice:0")
        for view in t.frame["views"]:
            card=view["stackItems"][0]["source"]
            assert card["printingKey"]==KEYS[name] and not card["creature"]
        main(t,turn)
        src=key(permanent(t.own,name))
        pilot=key(permanent(t.own,"Gigantosaurus"))
        flags={k.upper().replace(" ","_") for k in spec["keys"]}
        need=spec["ops"][0][1]

        def verify(animated):
            for view in t.frame["views"]:
                card=permanent(view["players"][0],name)
                assert card["creature"]==animated and card["hasSicknessState"]==animated
                assert card["currentType"]==("Artifact Creature Vehicle" if animated else "Artifact Vehicle")
                assert set(card["keywords"])==flags | (set() if animated else {"CREW"})
                if animated:
                    assert [card["power"],card["toughness"]]==list(map(int,spec["lines"][2][3:].split("/")))
                else:
                    assert card["currentKeywordDetails"]==[f"CREW:{need}"]

        def start():
            t.choose(src)
            if spec["mana"]:
                assert t.request["kind"]=="dialog"
                t.choose(next(k for k,v in t.options.items() if v==spec["trigger"]))
            assert t.request["kind"]=="InputSelectCardsFromList" and "搭载" in t.request["message"]
            assert set(t.options)=={pilot,"cancel"}
            t.choose("ok",reject=True)
            t.choose(pilot)
            assert not permanent(t.own,"Gigantosaurus")["tapped"]

        verify(False)
        start()
        t.choose("cancel")
        assert not permanent(t.own,"Gigantosaurus")["tapped"]
        start()
        t.choose("ok")
        assert permanent(t.own,"Gigantosaurus")["tapped"]
        verify(False)
        for view in t.frame["views"]:
            assert view["stackItems"][0]["description"]==spec["trigger"]
            assert view["stackItems"][0]["source"]["zone"]=="Battlefield"
        main(t,turn)
        verify(True)
        assert permanent(t.own,name)["summoningSick"]==("Haste" not in spec["keys"])
        assert src not in t.options
        main(t,turn+2)
        verify(False)
        if spec["mana"]:
            if "IsPresent" in spec["mana"]:
                start()
                t.choose("ok")
                main(t,turn+2)
                verify(True)
            for sym in ("C" if spec["mana"].startswith("C") else "WUBRG"):
                t.choose(src)
                t.choose(next(k for k,v in t.options.items() if v.endswith("{"+sym+"}。")))
                assert permanent(t.own,name)["tapped"]
                t.choose("undo-mana")
                assert not permanent(t.own,name)["tapped"]
