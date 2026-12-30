"""Two printings of the same card, copied from seat 2. Use a real worker."""
from unittest.mock import patch

from frontier_checks import key
from land_smoke import table, KEYS
from static_smoke import main
from pipeline_smoke import pay


def variants():
    land = "Mana Confluence"
    spell = "Cackling Counterpart"
    arts = ("10E/336", "AER/167")
    with patch.dict(KEYS, dict(zip(("early", "late"), arts))):
        with table({spell: 12, "early": 8, "late": 11, land: 29}, 2, life=100) as t:
            for variant in arts:
                src = next(c for c in t.own["hand"] if c["printingKey"] == variant)
                t.choose(key(src))
                main(t, 1)
            casts = 0
            for turn in range(1, 35, 2):
                main(t, turn)
                if any(c["name"] == land for c in t.own["hand"]):
                    t.use("hand", land)
                if sum(c["land"] for c in t.own["battlefield"]) < (7 if casts else 3):
                    continue
                pay(t, "GGGGGUU" if casts else "GUU")
                target = next(c for c in t.own["battlefield"] if c["printingKey"] == arts[1-casts])
                t.use("graveyardCards" if casts else "hand", spell)
                t.choose(key(target))
                for view in t.frame["views"]:
                    item, = view["stackItems"]
                    assert item["targets"][0]["id"] == target["id"]
                main(t, turn)
                casts += 1
                for view in t.frame["views"]:
                    copies = [c for c in view["players"][1]["battlefield"] if c.get("copy")]
                    assert [c["printingKey"] for c in copies] == list(reversed(arts))[:casts]
                    assert all(c["currentArtPrintingKey"] == c["printingKey"] == c["tokenSourcePrintingKey"]
                               and c["name"] == "Ornithopter" and c["token"] for c in copies)
                if casts == 2:
                    return
            raise AssertionError("did not cast both ways")


def timing():
    land, spell = "Mana Confluence", "Flash Photography"
    with table({spell:12, "Ornithopter":8, land:40}, 2, life=100, opponent={"Memnite":60}) as t:
        for i in range(6):
            main(t, 2*i+1)
            t.use("hand", land)
            if not i:
                t.use("hand", "Ornithopter")
                t.forward(lambda:t.seat==1 and t.view["turn"]==2 and t.view["phase"]=="MAIN1")
                t.choose(next(o for o in t.options if o.startswith("card:")))
        for j in (0,1):
            t.forward(lambda:t.seat==2 and t.view["turn"]==12+2*j and t.view["phase"]=="MAIN1")
            pay(t, "GGGGUU" if j else "GGUU")
            target = next(c for c in t.own["battlefield"] if c["land"])
            t.use("graveyardCards" if j else "hand", spell)
            assert set(t.options) == {"cancel", *map(key,t.own["battlefield"])}
            t.choose(key(t.opp["battlefield"][0]), reject=True)
            t.choose(key(target))
            t.forward(lambda:not t.view["stackCount"])
            copies = [c for c in t.own["battlefield"] if c.get("copy")]
            assert len(copies) == j+1 and copies[-1]["land"] and not copies[-1]["tapped"]


def mana_cost():
    land, spell = "Mana Confluence", "Flash Photography"
    with table({spell:12, land:48}, 1, life=100) as t:
        for i in range(4):
            main(t, 2*i+1)
            t.use("hand", land)
        pay(t, "GGUU")
        t.use("hand", spell)
        t.choose(key(t.own["battlefield"][0]))
        main(t, 7)
        c, = [c for c in t.own["battlefield"] if c.get("copy")]
        before = t.own
        t.choose(key(c))
        assert set(t.options.values()) == {"取消", *("{T}: 支付1点生命，加{" + color + "}。" for color in "WUBRG")}
        t.choose("cancel")
        assert t.own == before
        t.choose(key(c))
        t.choose(next(k for k, label in t.options.items() if label.endswith("{U}。")))
        for view in t.frame["views"]:
            owner = view["players"][0]
            assert owner["life"] == before["life"] - 1
            assert next(card for card in owner["battlefield"] if card["id"] == c["id"])["tapped"]
        t.choose("undo-mana")
        assert t.own == before


def hidden():
    land, body, spell = "Mana Confluence", "Birchlore Rangers", "Croaking Counterpart"
    with table({spell:12,land:48}, 1, life=100, opponent={body:12,"Forest":48}) as t:
        def use(name):
            t.choose(key(next(c for c in t.frame["views"][1]["players"][1]["hand"] if c["name"] == name)))
        for i in range(3):
            main(t, 2*i+1)
            t.use("hand", land)
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2*i+2
                      and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
            use("Forest")
            if i == 2:
                use(body)
                t.choose(next(k for k,v in t.options.items() if "面朝下" in v))
        main(t, 7)
        pay(t, "GGU")
        t.use("hand", spell)
        target = next(c for c in t.opp["battlefield"] if c.get("faceDown"))
        assert t.options[key(target)] == "面朝下的生物", t.options
        assert not target["printingKey"] and body not in str(target)
        t.choose(key(target))
        main(t, 7)
        for view in t.frame["views"]:
            c, = [c for c in view["players"][0]["battlefield"] if c.get("copy")]
            assert c["name"] == "无名衍生物" and not c["printingKey"]
            assert c["power"] == c["toughness"] == 1 and c["currentType"] == "Creature Frog"
            assert not c["currentRules"] and body not in str(c)


if __name__ == "__main__":
    variants()
    print("PASS per-object art")
    timing()
    print("PASS conditional flash")
    hidden()
    print("PASS hidden identity")
    mana_cost()
    print("PASS copied mana cost and undo")

