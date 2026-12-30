"""Exercise each cost/colour pair, including two activations from the same source."""
from land_smoke import table
from static_smoke import main,permanent
from equipment_smoke import key
from batch76_smoke import fuel_symbols

def check_modes(name,spec,colors):
    from pipeline_smoke import pay
    prices={"T":"{T}", "1 T":"{1}，{T}", "1":"{1}", "1 G":"{1}{G}", "Sac<1/CARDNAME>":"牺牲此神器"}
    with table({name:12,"Mana Confluence":48},1,life=40) as t:
        for i in range(len(colors)):
            turn=1+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
        pay(t,colors)
        t.use("hand",name)
        main(t,turn)
        if spec["creature"]:
            assert key(permanent(t.own,name)) not in t.options
        main(t,turn+2)
        expected={}
        for cost,(out,tap,sac) in zip(spec["prices"],spec["ops"]):
            for color in "WUBRG" if out=="Any" else out:
                expected[prices[cost]+"：加{"+color+"}。"]=(fuel_symbols(cost),color,tap,sac)
        for text,(fuel,color,tap,sac) in expected.items():
            initial=t.own
            pay(t,fuel)
            before=t.own
            t.use("battlefield",name)
            assert sorted(t.options.values())==sorted([*expected,"取消"]),t.options
            t.choose("choice:99",reject=True)
            t.choose("cancel")
            assert t.own==before
            t.use("battlefield",name)
            t.choose(next(k for k,v in t.options.items() if v==text))
            pool=[int(c==color) for c in "WUBRGC"]
            assert t.own["manaPool"]==pool and t.own["life"]==before["life"]
            if sac:
                assert not any(c["name"]==name for c in t.own["battlefield"])
                assert any(c["name"]==name for c in t.own["graveyardCards"])
            else:
                assert permanent(t.own,name)["tapped"]==bool(tap)
                if "Sac<1/CARDNAME>" in spec["prices"]:
                    paid=t.own
                    t.choose(key(permanent(t.own,name)))
                    assert len(t.options)==2 and t.options["choice:0"].startswith("牺牲")
                    t.choose("choice:0")
                    assert t.own["manaPool"]==[n*2 for n in pool]
                    assert any(c["name"]==name for c in t.own["graveyardCards"])
                    t.choose("undo-mana")
                    assert t.own==paid
            t.choose("undo-mana")
            assert t.own==before
            for _ in fuel:
                t.choose("undo-mana")
            assert t.own==initial
