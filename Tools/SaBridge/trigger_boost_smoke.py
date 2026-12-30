"""Public trigger descriptions, ordering and cleanup on both sides of the table."""
from delve_smoke import submit
from land_smoke import table
from pump_smoke import deploy, main, resolve


def check_trigger(item, source, text):
    assert item["kind"] == "trigger" and item["source"]["id"] == source
    assert item["description"] == text and not item.get("targets")


def prowess(first):
    monk = "Monastery Swiftspear"
    with table({"Mountain": 10, "Tormod's Crypt": 36, monk: 14}, first) as t:
        source = deploy(t, "Mountain", monk, 1)

        def check(n):
            for view in t.frame["views"]:
                card, = [c for c in view["players"][first-1]["battlefield"] if c["id"] == source]
                assert set(card["keywords"]) == {"PROWESS", "HASTE"}
                assert not card.get("grantedKeywords") and not card.get("counters")
                assert (card["power"], card["toughness"]) == (1+n, 2+n)
                assert card.get("hasStatBaseline", False) == (n > 0)
                if n:
                    assert (card["basePower"], card["baseToughness"]) == (1, 2)

        for n in (0, 1):
            t.use("hand", "Tormod's Crypt")
            check(n)
            for view in t.frame["views"]:
                trigger, spell = view["stackItems"]
                check_trigger(trigger, source, "直到回合结束，此生物得+1/+1。")
                assert spell["kind"] == "spell" and spell["source"]["name"] == "Tormod's Crypt"
            t.choose("ok")
            t.choose("ok")
            assert t.view["stackCount"] == 1
            check(n+1)
            resolve(t)
            check(n+1)
        main(t, 2)
        check(0)


def paired(first, mentor):
    name = "Monastery Mentor" if mentor else "Seeker of the Way"
    prowess_text = "直到回合结束，此生物得+1/+1。"
    other = "派出1个1/1白色修行僧衍生生物，且具有灵技。" if mentor else "直到回合结束，此生物获得系命异能。"
    lands = 29 if first == 1 else 26
    with table({"Plains": lands, "Tormod's Crypt": 54-lands, name: 6}, first) as t:
        source = deploy(t, "Plains", name, 3 if mentor else 2)
        for n in (0, 1):
            old = [c["id"] for c in t.own["battlefield"] if c.get("token")]
            t.use("hand", "Tormod's Crypt")
            assert t.request["kind"] == "OrderAbilities" and t.seat == first
            choices = [o["ability"] for o in t.request["options"] if "ability" in o]
            order = [(source, prowess_text), (source, other)]
            if first == 2:
                order.reverse()
            if mentor and n:
                order.insert(1, (old[0], prowess_text))
            ids = {(a["source"]["id"], a["description"]): a["id"] for a in choices}
            assert len(choices) == len(set(ids.values())) == len(order)
            submit(t, [1]*len(order), reject=True)
            submit(t, [ids[key] for key in order])
            for done in range(len(order)+1):
                assert t.request["kind"] == "InputPassPriority"
                for view in t.frame["views"]:
                    items = view["stackItems"]
                    assert len(items) == 1+len(order)-done and items[-1]["kind"] == "spell"
                    for item, (key, text) in zip(items, order[done:]):
                        check_trigger(item, key, text)
                    field = view["players"][first-1]["battlefield"]
                    host, = [c for c in field if c["id"] == source]
                    pt = 2+n+int((source, prowess_text) in order[:done])
                    assert (host["power"], host["toughness"]) == (pt, pt)
                    active = int((source, other) in order[:done])
                    assert ("LIFELINK" in host["keywords"]) == (not mentor and n+active > 0)
                    monks = [c for c in field if c.get("token")]
                    assert len(monks) == (n+active if mentor else 0)
                    for c in monks:
                        assert c["tokenSourcePrintingKey"] == host["printingKey"]
                        assert c["keywords"] == ["PROWESS"] and c["currentRules"] == "灵技"
                        pt = 1+int((c["id"], prowess_text) in order[:done])
                        assert (c["power"], c["toughness"]) == (pt, pt)
                t.choose("ok")
                t.choose("ok")
            assert not t.view["stackItems"]
        main(t, 6 if mentor else 4)
        for c in t.own["battlefield"]:
            if c["id"] == source or c.get("token"):
                assert c["keywords"] == ["PROWESS"] and not c.get("hasStatBaseline")


def landfall(first):
    dog = "Akoum Hellhound"
    with table({"Mountain": 36, dog: 24}, first) as t:
        deploy(t, "Mountain", dog, 1)
        main(t, 3)
        t.use("hand", "Mountain")
        resolve(t)
        t.use("hand", dog)
        resolve(t)
        main(t, 5)
        t.use("hand", "Mountain")
        assert t.request["kind"] == "OrderAbilities" and t.seat == first
        ordered = [o["ability"] for o in reversed(t.request["options"]) if "ability" in o]
        ids = [a["source"]["id"] for a in ordered]
        assert len(ordered) == len(set(ids)) == 2
        text = "直到回合结束，此生物得+2/+2。"
        assert all(a["description"] == text for a in ordered)
        submit(t, [a["id"] for a in ordered])
        for done in range(3):
            for view in t.frame["views"]:
                assert len(view["stackItems"]) == 2-done
                for item, key in zip(view["stackItems"], ids[done:]):
                    check_trigger(item, key, text)
                dogs = {c["id"]: c for c in view["players"][first-1]["battlefield"] if c["name"] == dog}
                for i, key in enumerate(ids):
                    delta = 2 if i < done else 0
                    assert (dogs[key]["power"], dogs[key]["toughness"]) == (delta, delta+1)
            if done < 2:
                t.choose("ok")
                t.choose("ok")

    with table({"Plains": 36, "Fledgling Griffin": 24}, first) as t:
        source = deploy(t, "Plains", "Fledgling Griffin", 2)
        main(t, 5)
        t.use("hand", "Plains")
        check_trigger(t.view["stackItems"][0], source, "直到回合结束，此生物获得飞行异能。")
        for phase in ("pending", "active", "expired"):
            if phase == "active":
                resolve(t)
            if phase == "expired":
                main(t, 6)
            card, = [c for c in t.own["battlefield"] if c["id"] == source]
            expected = ["FLYING"] if phase == "active" else []
            assert card["keywords"] == card.get("grantedKeywords", []) == expected


if __name__ == "__main__":
    for seat in (1, 2):
        prowess(seat)
        paired(seat, True)
        paired(seat, False)
        landfall(seat)
        print("PASS prowess, landfall, order and cleanup", seat)
