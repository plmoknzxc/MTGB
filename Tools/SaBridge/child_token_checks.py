"""Exercise successive generations without changing the original printing."""
from frontier_checks import key, until
from land_smoke import KEYS, table
from static_smoke import main, permanent
from pipeline_smoke import pay
from evasion_smoke import play_other
from token_events import CASES, CHILDREN, UNIT_RULES
from catalog import ARTIFACT_TOKENS


def check(name, spec, colors):
    kind = spec["target"].removeprefix("child_")
    boar = kind == "boar"
    first = CASES[name]["key"]
    chain = {
        "egg": [("Dragon Egg Token",0,1),("Dragon Token",2,1)],
        "worm": [("Fish Token",3,1), ("Whale Token",6,1), ("Kraken Token",9,1)],
        "boar": [("Boar Token",1,3), ("Food Token",0,1)],
        "ooze": [("Ooze Token",2,2), ("Ooze Token",1,2)],
    }[kind]
    with table({name:12,"Mana Confluence":48}, 1, life=100,
               opponent={"Swamp":30,"Murder":30}) as t:
        for i in range(len(colors)):
            turn=1+2*i
            main(t,turn)
            t.use("hand","Mana Confluence")
            if i<3:
                until(t,lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
                play_other(t,"Swamp")
        pay(t,colors)
        t.use("hand",name)
        if kind=="egg":
            turn+=2
            main(t,turn)
            t.use("hand","Mana Confluence")
        elif not boar:
            main(t,turn)
            src=key(permanent(t.own,name))
        template=first
        label=CASES[name]["label"]
        text=spec["trigger"]
        total=0
        for i,(title,size,amount) in enumerate(chain):
            if i or kind in ("worm","ooze"):
                until(t,lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
                play_other(t,"Murder")
                if i:
                    assert t.options[src].startswith(previous_label),t.options
                t.choose(src)
                until(t,lambda:any(x["description"]==text for x in t.view["stackItems"]))
                if i:
                    total-=1
                turn+=2
            for view in t.frame["views"]:
                item,=view["stackItems"]
                assert item["description"]==text
                card=item["source"]
                if i:
                    assert key(card)==src and card["tokenSourcePrintingKey"]==KEYS[name]
                else:
                    assert card["printingKey"]==KEYS[name]
            until(t,lambda:not t.view["stackCount"])
            total+=amount
            text=ARTIFACT_TOKENS["Food"][2] if title=="Food Token" else UNIT_RULES.get(template,"")
            for view in t.frame["views"]:
                tokens=[c for c in view["players"][0]["battlefield"] if c.get("token")]
                assert len(tokens)==total
                made=[c for c in tokens if c["name"]==title and (not size or c["power"]==size)]
                assert len(made)==amount
                for c in made:
                    assert c["ownerSeat"]==1 and c["tokenSourcePrintingKey"]==KEYS[name]
                    assert c.get("currentRules","")==text
                    if size:
                        assert c["toughness"]==size
            src=key(made[0])
            if i+1<len(chain):
                previous_label=label
                template,_,label,_=CHILDREN[template]
        if kind=="worm":
            until(t,lambda:t.seat==2 and t.view["turn"]==turn+1 and t.view["phase"]=="MAIN1")
            play_other(t,"Murder")
            assert t.options[src].startswith("巨海兽")
            t.choose(src)
            until(t,lambda:not t.view["stackCount"])
            assert not any(c.get("token") for c in t.own["battlefield"])
        if kind=="egg":
            main(t,turn)
            pay(t,"R")
            t.choose(src)
            main(t,turn)
            assert next(c for c in t.own["battlefield"] if key(c)==src)["power"]==3
        if boar:
            main(t,turn)
            pay(t,"GG")
            before=t.own["life"]
            t.choose(src)
            assert t.view["stackItems"][0]["description"]=="你获得3点生命。"
            main(t,turn)
            assert t.own["life"]==before+3
            assert not any(key(c)==src for c in t.own["battlefield"])

    if boar:
        simultaneous(name, colors)


def simultaneous(name, colors):
    """A board wipe must still identify each departed token during ordering."""
    from delve_smoke import submit
    land = "Mana Confluence"
    with table({name: 12, "Wrath of God": 4, land: 44}, 1, life=100,
               opponent={"Island": 60}) as t:
        for i in range(len(colors)):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", land)
        pay(t, colors)
        t.use("hand", name)
        main(t, turn)
        ids = {c["id"] for c in t.own["battlefield"] if c.get("token")}
        assert len(ids) == 3
        turn += 2
        main(t, turn)
        pay(t, "WWGG")
        t.use("hand", "Wrath of God")
        until(t, lambda: t.request["kind"] == "OrderAbilities")

        def check_sources(items):
            assert len(items) == 3 and {o["source"]["id"] for o in items} == ids
            for o in items:
                assert o["source"]["tokenSourcePrintingKey"] == KEYS[name]
                assert "派出一个食品" in o["description"]

        check_sources([o["ability"] for o in t.request["options"] if o["id"].startswith("order:")])
        submit(t, [3, 2, 1])
        until(t, lambda: t.view["stackCount"] == 3)
        for view in t.frame["views"]:
            check_sources(view["stackItems"])
        main(t, turn)
        for view in t.frame["views"]:
            food = [c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len(food) == 3
            assert all(c["name"] == "Food Token" and c["tokenSourcePrintingKey"] == KEYS[name] for c in food)
