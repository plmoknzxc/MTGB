"""Exercise both choices with the exact same printing as the normal spell."""
from land_smoke import table, KEYS
from static_smoke import main
from search_smoke import candidates


def cycle(name,spec):
    mana=spec["cycling"].split()
    count=sum(int(m) if m.isdigit() else 1 for m in mana)
    land={"R":"Mountain","U":"Island","G":"Forest","B":"Swamp","W":"Plains"}.get(mana[-1],"Swamp")
    with table({name:12,land:48},1) as t:
        for i in range(count):
            main(t,1+2*i)
            t.use("hand",land)
        original=t.own
        for retry in (False,True):
            card=t.use("hand",name)
            assert t.request["kind"]=="dialog" and t.request["sourceCard"]==card
            choice,=[o for o in t.request["options"] if o.get("faceKind")=="activation"]
            assert "循环" in choice["label"] and "弃掉此牌" in choice["label"]
            if not retry:
                t.choose("cancel")
                assert t.own==original
            else:
                t.choose(choice["id"])
        for v in t.frame["views"]:
            ability,=v["stackItems"]
            assert ability["kind"]=="ability"
            assert v["players"][0]["graveyardCards"][-1]["printingKey"]==KEYS[name]
        if spec["search"]:
            t.forward(lambda:t.request["kind"]=="InputSelectCardsFromList")
            choices=candidates(t)
            assert {o["card"]["name"] for o in choices}=={land}
            t.choose(choices[0]["id"])
            t.choose("ok")
            assert t.request["kind"]=="RevealCards" and t.request["previewCards"][0]["name"]==land
            t.choose("confirm-cards")
        t.forward(lambda:not t.view["stackCount"] and t.request["kind"]=="InputPassPriority")
        assert len(t.own["hand"])==len(original["hand"])
        assert t.own["libraryCount"]==original["libraryCount"]-1
        assert t.own["graveyard"]==[name]
