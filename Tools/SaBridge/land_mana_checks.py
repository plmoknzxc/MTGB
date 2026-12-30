"""Drive all available land outputs over the same two-player wire as the client."""
from land_smoke import KEYS, table
from static_smoke import main, permanent

BASIC = dict(zip("WUBRG", ("Plains","Island","Swamp","Mountain","Forest")))

def check(name, spec, first=1):
    modes = spec["modes"]
    helpers = []
    for output, qty, op, _ in modes:
        if op in BASIC.values():
            helpers.append(op)
        elif op == "seven":
            helpers.extend(["Forest"] * 6)
        elif op == "industry":
            helpers.append("Ancient Den")
        elif op == "hybrid":
            helpers.append(BASIC[output[0]])
        elif op == "early":
            helpers.append("Forest")
        elif op in ("assist","sacrifice"):
            helpers.extend(["Memnite","Memnite"])
    if not helpers:
        helpers = ["Forest"] * max([qty for _,qty,_,_ in modes] + [0])
    pool = {name:12, **{n:48//len(set(helpers)) for n in helpers}} if helpers else {name:60}
    with table(pool,first) as t:
        assert t.use("hand",name)["printingKey"]==KEYS[name]
        start = permanent(t.own,name)
        assert start["tapped"]==(spec["target"] not in ("normal","citadel","charged")),name
        if spec["target"]=="charged":
            assert start.get("counters")==[dict(kind="CHARGE",label="充电",count=1)]
        if start["tapped"]:
            assert "card:"+str(start["id"]) not in t.options
        turn=1
        if start["tapped"] or helpers:
            turn=3
            main(t,turn)
        for i,helper in enumerate(helpers):
            if i and helper!="Memnite":
                turn+=2
                main(t,turn)
            if len(helpers)==6 and i==5:
                # With only six lands the double-colourless mode is unavailable.
                t.use("battlefield",name)
                assert [v for k,v in t.options.items() if k!="cancel"]==["{T}：加{C}。"]
                t.choose("cancel")
            t.use("hand",helper)
            main(t,turn)
        before=t.own
        expected={}
        for out,fuel,op,price in modes:
            outputs = "WUBRG" if out=="*" else out.split("/")
            if op=="legendPair":
                outputs=[a+b for i,a in enumerate("WUBRG") for b in "WUBRG"[i:]]
            for symbols in outputs:
                label = price+"：加"+"".join("{"+x+"}" for x in symbols)+"。"
                assert label not in expected
                expected[label]=(symbols,op,fuel)
        t.use("battlefield",name)
        assert t.request["kind"]=="dialog" and t.request["message"]=="getAbilityToPlay"
        choices={k:v for k,v in t.options.items() if k!="cancel"}
        assert len(choices)==len(expected) and set(choices.values())==set(expected),(name,choices,expected)
        t.choose("choice:999",reject=True)
        t.choose("cancel")
        assert t.own==before
        for key,label in choices.items():
            symbols,op,fuel=expected[label]
            t.use("battlefield",name)
            assert t.options[key]==label
            t.choose(key)
            if op in ("assist","sacrifice"):
                assert ("牺牲" if op=="sacrifice" else "横置") in t.request["message"],t.request
                t.choose("cancel")
                assert t.own==before
                t.use("battlefield",name)
                t.choose(key)
                t.choose("card:"+str(permanent(before,"Memnite")["id"]))
                t.choose("ok")
            assert t.request["kind"]=="InputPassPriority"
            assert t.own["manaPool"]==[symbols.count(x) for x in "WUBRGC"],(name,label,t.own["manaPool"])
            assert t.own["life"]==before["life"]-{"industry":1,"devoid":1,"legendLife":2}.get(op,0)
            if op=="self":
                assert any(c["printingKey"]==KEYS[name] for c in t.own["graveyardCards"])
            else:
                assert permanent(t.own,name)["tapped"]
            if spec["target"]=="charged":
                counters=permanent(t.own,name).get("counters",[])
                assert counters==([] if op=="charge" else start["counters"])
            if op=="assist":
                assert permanent(t.own,"Memnite")["tapped"]
            if op=="sacrifice":
                assert "Memnite" in t.own["graveyard"]
            assert sum(c["tapped"] for c in t.own["battlefield"] if c["name"]!=name)==fuel+int(op=="assist")
            t.choose("undo-mana")
            assert t.own==before,(name,label)
        if spec["target"]=="charged":
            t.use("battlefield",name)
            t.choose(next(k for k,v in t.options.items() if "{G}" in v))
            main(t,3)
            t.use("battlefield",name)
            assert [v for k,v in t.options.items() if k!="cancel"]==["{T}：加{C}。"]
