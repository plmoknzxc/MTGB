"""Spend explicit objects on token spells and abilities via the two-seat protocol."""
from evasion_smoke import play_other
from frontier_checks import key, until
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main, permanent
from token_events import CASES

# Extra mana after casting the source, number to select, tap vs sacrifice.
PRICES = {
    "evangel": ("G", 1, True), "cohort": ("", 1, True),
    "priest": ("", 2, True), "elves": ("", 5, True),
    "shaman": ("GGGB", 1, False), "warrens": ("GGR", 2, False),
    "claw": ("", 2, False), "rebirth": ("", 1, False),
}


def check(name, spec, colors):
    kind = spec["target"][8:]
    if kind not in PRICES:
        return value_payment(name, spec, kind, colors)
    price, count, tap = PRICES[kind]
    auto = kind in {"elves", "cohort", "shaman", "warrens"}
    body = "Universal Automaton" if auto else "Memnite"
    spell = kind == "rebirth"
    with table({name: 11, body: 24, "Mana Confluence": 25}, 1, life=100,
               opponent={"Mountain": 30, "Shock": 30}) as t:
        for i in range(len(colors)):
            turn = 1+2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if auto:
                pay(t, "G")
            t.use("hand", body)
            main(t, turn)
            if i == 0 and kind == "priest":
                until(t, lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
                play_other(t, "Mountain")
        turn += 2
        main(t, turn)
        pay(t, colors)
        if spell:
            src = key(next(c for c in t.own["hand"] if c["name"] == name))
        else:
            t.use("hand", name)
            main(t, turn)
            src = key(permanent(t.own, name))
            if tap and kind != "elves":
                assert src not in t.options
            if kind != "elves":
                turn += 2
                main(t, turn)
            if kind == "priest":
                t.use("hand", body)
                main(t, turn)
                assert src not in t.options
                until(t, lambda: t.seat == 2 and t.view["turn"] == turn)
                play_other(t, "Shock")
                t.choose(key(permanent(t.own, body)))
                until(t, lambda: t.seat == 1 and not t.view["stackCount"])
            for i in range(len(price)-len(colors)):
                if i:
                    turn += 2
                    main(t, turn)
                t.use("hand", "Mana Confluence")
            pay(t, price)
        bodies = [key(c) for c in t.own["battlefield"] if c["name"] == body]
        eligible = set(bodies)
        if kind in ("shaman", "elves"):
            eligible.add(src)
        before = t.own
        t.choose(src)
        assert t.request["kind"] == "InputSelectCardsFromList", t.request
        assert spec["cost"] in t.request["message"], t.request
        assert set(t.options) == eligible | {"cancel"}, (eligible, t.options)
        t.choose("card:999999", reject=True)
        t.choose(bodies[0])
        assert ("ok" in t.options) == (count == 1)
        t.choose("cancel")
        assert before == t.own and not t.view["stackCount"]
        t.choose(src)
        selected = ([src] if kind in ("shaman", "elves") else []) + list(reversed(bodies))
        for pick in selected[:count]:
            assert "ok" not in t.options
            t.choose(pick)
        assert t.own == before
        t.choose("ok")
        spent = set(selected[:count])
        if tap:
            spent.add(src)
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["printingKey"] == KEYS[name]
            assert item["description"] == spec["trigger"], item["description"]
            field = view["players"][0]["battlefield"]
            assert not any(c.get("token") for c in field)
            if tap:
                assert {key(c) for c in field if key(c) in eligible | {src} and c["tapped"]} == spent
            else:
                assert {key(c) for c in field} & eligible == eligible - spent
        until(t, lambda: not t.view["stackCount"])
        _, amount, tapped = spec["ops"][0]
        _, power, toughness, *_ = CASES[name]["key"].split("_")
        for view in t.frame["views"]:
            made = [c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len(made) == amount
            for card in made:
                assert card["tokenSourcePrintingKey"] == KEYS[name]
                assert card["ownerSeat"] == 1 and card["tapped"] == bool(tapped)
                assert (card["power"], card["toughness"]) == (int(power), int(toughness))


def value_payment(name, spec, kind, colors):
    prices = {"gisa": "B", "ooze": "GG", "bed": "GUU", "pests": "", "carrion": "",
              "influence": "", "soil": "G", "bearscape": "GG", "dead": "GGR",
              "caller": "GGGB", "marshal": "GGB"}
    price = prices[kind]
    spell = kind in ("pests", "carrion")
    grave = kind in ("soil", "bearscape", "marshal", "caller", "dead")
    body = "Blood Pet" if grave else "Wind Drake"
    with table({name: 11, body: 24, "Mana Confluence": 25}, 1, life=100,
               opponent={"Swamp": 30, "Blood Pet": 30}) as t:
        for i in range(max(len(colors), len(price), 3)):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if grave and i < 2:
                pay(t, "B")
                t.use("hand", body)
                main(t, turn)
                t.use("battlefield", body)
                t.choose("choice:0")
                if kind == "soil":
                    def opponent_main():
                        until(t, lambda: t.seat == 2 and t.view["turn"] == turn+1
                              and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
                    opponent_main()
                    play_other(t, "Swamp")
                    play_other(t, body)
                    opponent_main()
                    t.choose(key(permanent(t.opp, body)))
                    t.choose("choice:0")
        if not grave and kind != "influence":
            pay(t, "GGU")
            t.use("hand", body)
            main(t, turn)
        turn += 2
        main(t, turn)
        pay(t, colors)
        if spell:
            src = key(next(c for c in t.own["hand"] if c["name"] == name))
        else:
            t.use("hand", name)
            main(t, turn)
            turn += 2
            main(t, turn)
            src = key(permanent(t.own, name))
            pay(t, price)
        if grave:
            own = [key(c) for c in t.own["graveyardCards"]]
            eligible = own
            if kind == "soil":
                eligible = own + [key(c) for c in t.opp["graveyardCards"]]
                assert len(eligible) == 4
            picks = eligible[-2:] if kind in ("soil", "bearscape") else eligible[-1:]
        elif kind == "influence":
            eligible = [key(c) for c in t.own["hand"] if c["name"] == "Mana Confluence"]
            picks = eligible[:1]
        else:
            eligible = picks = [key(permanent(t.own, body))]
        before = t.own
        t.choose(src)
        assert t.request["kind"] == "InputSelectCardsFromList", t.options
        assert spec["cost"] in t.request["message"]
        assert set(t.options) == set(eligible) | {"cancel"}, (eligible,t.options)
        assert all(o.get("card") for o in t.request["options"] if o["id"].startswith("card:"))
        t.choose(picks[0])
        if kind == "soil":
            assert not set(own).intersection(t.options)
            t.choose(own[0], reject=True)
            t.choose(picks[0])
            assert set(t.options) == set(eligible) | {"cancel"}
        t.choose("cancel")
        assert t.own == before
        t.choose(src)
        for chosen in picks:
            t.choose(chosen)
        t.choose("ok")
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["source"]["printingKey"] == KEYS[name]
            assert item["description"] == spec["trigger"], item["description"]
            player = view["players"][0]
            assert not any(c.get("token") for c in player["battlefield"])
            if grave:
                payer = view["players"][int(kind == "soil")]
                assert payer["exileCount"] == len(picks)
                assert len(payer["graveyardCards"]) == 2 - len(picks)
            else:
                assert player["graveyard"] == (["Mana Confluence"] if kind=="influence" else [body])
        until(t, lambda: not t.view["stackCount"])
        amount = {"bed":3, "gisa":2, "pests":2, "carrion":2}.get(kind,1)
        _, power, toughness, *_ = CASES[name]["key"].split("_")
        stats = (2,2) if kind=="ooze" else (int(power),int(toughness))
        for view in t.frame["views"]:
            made = [c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len(made) == amount, (name, len(made))
            for card in made:
                assert card["tokenSourcePrintingKey"] == KEYS[name]
                assert card["ownerSeat"] == 1 and card["tapped"] == (kind in ("caller", "marshal"))
                assert (card["power"], card["toughness"]) == stats
        if kind == "dead":
            until(t, lambda: t.view["stackCount"] > 0)
            assert "牺牲" in t.view["stackItems"][0]["description"]
            until(t, lambda: not t.view["stackCount"])
            assert not any(c.get("token") for c in t.own["battlefield"])
