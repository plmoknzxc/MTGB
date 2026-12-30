"""Replay resource token events using the existing two-seat MTGB wire actions."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from frontier_checks import key, until
from evasion_smoke import play_other
from token_events import CASES


def check(name, spec, colors):
    from pipeline_smoke import pay
    from token_event_checks import destroy
    kind = spec["target"]
    helper = {"draw_two": "Reach Through Mists", "artisan": "Snakeskin Veil"}.get(kind, "Memnite")
    other = {"Swamp": 30, "Murder": 30}
    if kind == "tithe":
        other = {"Island": 60}
    if kind in ("tax", "dockside"):
        other = {"Memnite": 60}
    with table({name: 12, helper: 4, "Mana Confluence": 44}, 1, life=100, opponent=other) as t:
        def phase(seat):
            until(t, lambda: t.seat == seat and t.view["turn"] % 2 == seat % 2
                  and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
        def two_spells():
            phase(2)
            play_other(t, "Memnite")
            phase(2)
            play_other(t, "Memnite")

        victim = kind in ("trader", "oven", "morbid", "other", "vault", "mahadi", "descend")
        for i in range(max(2, len(colors))):
            turn = 1 + 2*i
            if i and kind == "tithe":
                phase(2)
                play_other(t, "Island")
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if not i and (victim or kind == "blight"):
                t.use("hand", helper)
                main(t, turn)
            if not i and kind == "dockside":
                two_spells()
        pay(t, colors)
        t.use("hand", name)
        assert any(item["source"]["printingKey"] == KEYS[name] for item in t.view["stackItems"])
        if kind in ("grave", "wanted", "morbid", "other", "vault", "mahadi", "descend"):
            main(t, turn)
            destroy(t, name if kind in ("grave", "wanted") else helper, own_turn=kind in ("morbid", "mahadi", "descend"))
        if spec["cost"]:
            phase(1)
            if kind not in ("grave", "morbid", "vault"):
                main(t, turn+2)
            pay(t, "G"*sum(int(i) for i in spec["cost"].split() if i.isdigit()))
            t.use("graveyardCards" if kind == "grave" else "battlefield", name)
        if kind in ("halfling", "duodrone", "combat", "bandit"):
            main(t, turn+2)
            until(t, lambda: t.request["kind"] == "InputAttack")
            t.choose(f"attack:{permanent(t.own,name)['id']}:player:2")
            t.choose("ok")
        if kind == "tax":
            two_spells()
        if kind in ("draw_two", "artisan"):
            main(t, turn+2)
            pay(t, "U" if kind == "draw_two" else "G")
            t.use("hand", helper)
            if kind == "artisan":
                t.choose(key(permanent(t.own, name)))
        event = "ability" if spec["cost"] else "spell" if kind == "bounty" else "trigger"
        def on_stack():
            return any(it["source"]["name"] == name and it["kind"] == event for it in t.view["stackItems"])
        until(t, on_stack)
        for view in t.frame["views"]:
            obj = next(it for it in view["stackItems"] if it["kind"] == event and it["source"]["name"] == name)
            assert obj["source"]["printingKey"] == KEYS[name]
            assert obj["description"] == spec["trigger"], obj["description"]
            assert not any(c.get("token") for pl in view["players"] for c in pl["battlefield"])
        if kind in ("blight", "bandit", "tithe"):
            until(t, lambda: t.request["kind"] == "InputConfirm")
            assert t.seat == (2 if kind == "tithe" else 1) and "珍宝" in t.request["message"]
            t.choose("no" if kind == "tithe" else "yes")
            if kind == "blight":
                assert "-1/-1" in t.request["message"], t.request
                t.choose(key(permanent(t.own, name)))
                t.choose("ok")
        until(t, lambda: any(c.get("token") for pl in t.view["players"] for c in pl["battlefield"]))
        _, amount, tapped = spec["ops"][0]
        for view in t.frame["views"]:
            for seat, pl in enumerate(view["players"], 1):
                made = [c for c in pl["battlefield"] if c.get("token")]
                gets = kind == "duodrone" or seat == (2 if kind == "wanted" else 1)
                assert len(made) == (amount if gets else 0), (seat, len(made))
                for card in made:
                    assert card["tokenSourcePrintingKey"] == KEYS[name] and not card["printingKey"]
                    assert card["ownerSeat"] == seat and card["tapped"] == bool(tapped)
                    assert "牺牲" in card["currentRules"] and not card["creature"]
        if kind == "wanted":
            return
        phase(1)
        token = next(c for c in t.own["battlefield"] if c.get("token"))
        if token["tapped"] or "food" in CASES[name]["key"]:
            main(t, t.view["turn"] + 2)
        if "food" in CASES[name]["key"]:
            pay(t, "GG")
        before = t.own
        t.choose(key(token))
        if "food" in CASES[name]["key"]:
            assert t.view["stackItems"][0]["description"] == "你获得3点生命。"
            until(t, lambda: not t.view["stackCount"])
            assert t.own["life"] == before["life"] + 3
        else:
            t.color("W")
            assert t.own["manaPool"][0] == before["manaPool"][0]+1
            t.choose("undo-mana")
            assert t.own == before
