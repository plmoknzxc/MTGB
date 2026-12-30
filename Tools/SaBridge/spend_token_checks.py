"""Token abilities with variable or multiple payments, through both seat views."""
from frontier_checks import key, until
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main, permanent
from token_event_checks import destroy
from token_events import CASES, UNIT_RULES


def check(name, spec, colors):
    kind = spec["target"].removeprefix("spend_")
    grave = kind in ("weft", "zola")
    body = "Blood Pet" if grave else "Snakeskin Veil" if kind == "counters" else "Memnite"
    price = {"basket":"GGG", "lackey":"GU", "weft":"GB", "throne":"G", "zola":"GGG",
             "spark":"R"}.get(kind, "")
    with table({name:11, body:24, "Mana Confluence":25}, 1, life=100,
               opponent={"Swamp":30, "Murder":30}) as t:
        for i in range(max(2, len(colors))):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if grave and i < 2:
                pay(t, "B")
                t.use("hand", body)
                main(t, turn)
                t.use("battlefield", body)
                t.choose("choice:0")
            if kind in ("evangel","altar") and i < 2:
                t.use("hand", body)
                main(t, turn)
        turn += 2
        main(t, turn)
        pay(t, colors)
        t.use("hand", name)
        main(t, turn)
        src = key(permanent(t.own, name))
        if kind == "lackey":
            destroy(t, name)
            turn += 4
        turn += 2
        main(t, turn)
        if kind == "lackey":
            src = key(next(c for c in t.own["graveyardCards"] if c["name"] == name))
        if kind == "counters":
            for _ in range(2):
                pay(t,"G")
                t.use("hand", body)
                t.choose(src)
                main(t,turn)
        pay(t, price)
        before = t.own
        bodies = [key(c) for c in before["battlefield"] if c["name"] == body]
        yard = [key(c) for c in before["graveyardCards"] if c["name"] == body]
        t.choose(src)
        if kind in ("basket","evangel","weft"):
            assert key(t.request["sourceCard"])==src
            ceiling = 4 if kind == "basket" else 2
            assert set(t.options) == {"cancel"} | {f"choice:{n}" for n in range(int(kind=="weft"), ceiling+1)}, t.options
            t.choose("cancel")
            assert t.own == before
            t.choose(src)
            t.choose("choice:3" if kind=="basket" else "choice:2")
        if kind in ("altar","spark","weft","evangel"):
            hand = [key(c) for c in before["hand"]]
            groups = {"altar":[(hand,1),(bodies,1)],"spark":[(hand,1)],
                      "weft":[(yard,2)],"evangel":[(bodies,2)]}[kind]
            for attempt in range(2):
                for j,(group,count) in enumerate(groups):
                    assert t.request["kind"] == "InputSelectCardsFromList"
                    assert set(t.options)==set(group)|{"cancel"},t.options
                    t.choose("card:999999",reject=True)
                    for pick in reversed(group[-count:]):
                        assert "ok" not in t.options
                        t.choose(pick)
                    assert "ok" in t.options and t.own==before
                    if not attempt and j==len(groups)-1:
                        t.choose("cancel")
                        assert t.own==before and not t.view["stackCount"]
                        t.choose(src)
                        if kind in ("evangel","weft"):
                            t.choose("choice:2")
                    else:
                        t.choose("ok")
        assert not any(c.get("token") for c in t.own["battlefield"])
        if kind in ("spark","altar"):
            assert len(t.own["hand"])==len(before["hand"])-1
            assert permanent(t.own,name)["tapped"]
        if kind=="altar":
            assert t.own["life"]==before["life"]-2
            assert {key(c) for c in t.own["battlefield"]}&set(bodies)=={bodies[0]}
        if kind in ("evangel","basket"):
            assert src not in {key(c) for c in t.own["battlefield"]}
        if kind in ("weft","lackey"):
            assert not ({key(c) for c in t.own["graveyardCards"]} & (set(yard) if kind=="weft" else {src}))
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["description"]==spec["trigger"] and item["source"]["printingKey"]==KEYS[name], item
        until(t,lambda: not t.view["stackCount"])
        template=CASES[name]["key"]
        pt=(4,4) if kind=="weft" else tuple(map(int,template.split("_")[1:3]))
        for view in t.frame["views"]:
            made=[c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len(made)==(3 if kind in ("evangel","basket") else 1),made
            for c in made:
                assert c["tokenSourcePrintingKey"]==KEYS[name] and not c["printingKey"]
                assert (c["power"],c["toughness"])==pt
                assert c["tapped"]==(kind in ("weft","zola"))
                if template in UNIT_RULES:
                    assert c["currentRules"]==UNIT_RULES[template]
        if kind=="spark":
            until(t,lambda: t.view["stackCount"])
            assert t.view["stackItems"][0]["description"]=="在结束步骤开始时，牺牲此衍生物。"
            until(t,lambda: not t.view["stackCount"])
            assert not any(c.get("token") for c in t.own["battlefield"])
