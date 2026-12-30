"""Run both seats through mana, damage, life payment and draw activations."""
from counter_smoke import main, table


def ability(t, name, number):
    source = t.use("battlefield", name)
    assert t.request["kind"] == "dialog" and t.request["message"] == "getAbilityToPlay"
    assert t.request["sourceCardId"] == source["id"]
    assert len(t.options) == number+1 and "cancel" in t.options, (name,t.options)


def choose_text(t, text):
    match, = [k for k,v in t.options.items() if text in v]
    t.choose(match)


def mana(first, name, amounts):
    with table({name:60},first) as t:
        t.use("hand", name)
        before = t.own
        ability(t,name,len(amounts))
        stale = t.request["requestId"]
        t.choose("cancel")
        assert t.own == before
        for symbol, loss in amounts.items():
            ability(t,name,len(amounts))
            t.choose("choice:0", reject=True, stale=stale)
            label, = [v for v in t.options.values() if symbol in v]
            assert bool(loss) == ("支付" in label or "伤害" in label)
            choose_text(t,symbol)
            assert t.own["life"] == 20-loss and t.own["battlefield"][0]["tapped"]
            assert t.own["manaPool"]["WUBRGC".index(symbol[1])] == symbol.count("{")
            assert not t.view["stackItems"] and "undo-mana" in t.options
            t.choose("undo-mana")
            assert t.own == before


def canopy(first):
    name = "Fiery Islet"
    with table({name:30,"Island":30},first) as t:
        t.use("hand",name)
        ability(t,name,2)
        assert all("牺牲" not in v for v in t.options.values())
        t.choose("cancel")
        main(t,3)
        t.use("hand","Island")
        before = t.own
        ability(t,name,3)
        choose_text(t,"{U}")
        assert t.own["life"] == 19
        t.choose("undo-mana")
        assert t.own == before
        ability(t,name,3)
        choose_text(t,"牺牲此地")
        item, = t.view["stackItems"]
        assert item["kind"]=="ability" and item["source"]["name"] == name
        assert item["description"] == "抓一张牌。"
        assert t.own["life"]==20 and t.own["handCount"]==before["handCount"]
        assert t.own["graveyard"]==[name] and t.own["battlefield"][0]["tapped"]
        assert "undo-mana" not in t.options
        t.choose("undo-mana",reject=True)
        t.forward(lambda: not t.view["stackItems"])
        assert t.own["handCount"]==before["handCount"]+1


def bot(first):
    with table({"Island":60},first,life=1,opponent={"Shivan Reef":30,"Thought Scour":30},ai=True) as t:
        main(t,3)
        assert t.opp["life"] == 1 and t.opp["battlefield"] and not t.opp["graveyard"]


if __name__ == "__main__":
    for first in (1,2):
        mana(first,"Shivan Reef",{"{C}":0,"{R}":1,"{U}":1})
        mana(first,"Ancient Tomb",{"{C}{C}":2})
        mana(first,"Mana Confluence",{"{"+c+"}":1 for c in "WUBRG"})
        mana(first,"Tarnished Citadel",{"{C}":0,**{"{"+c+"}":3 for c in "WUBRG"}})
        canopy(first)
        bot(first)
    print("Verified painful mana, rollback, AI safety and draw choices on both seats")
