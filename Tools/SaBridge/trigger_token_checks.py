"""Trigger, stack timing and optional costs for generated creatures."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from frontier_checks import key, until
from evasion_smoke import play_other
from token_events import CASES


def check(name, spec, colors):
    from pipeline_smoke import pay
    from token_event_checks import destroy
    kind = spec["target"].removeprefix("trigger_")
    helper, price = {
        "second_draw": ("Revitalize", "WG"), "damage": ("Shock", "R"),
        "aura": ("Holy Strength", "W"), "attached": ("Holy Strength", "W"),
        "merfolk": ("Merfolk of the Pearl Trident", "U"), "kicker": ("Ardent Soldier", "WGGG"),
        "enchant": ("Holy Strength", "W"), "hero": ("Giant Growth", "G"),
        "skald": ("Holy Strength", "W"), "scar": ("Scar", "B"),
        "life": ("Chaplain's Blessing", "W"), "pianist": ("Revitalize", "WG"),
        "sky": ("Tormod's Crypt", ""), "slide": ("Tormod's Crypt", ""),
    }.get(kind, ("Memnite", ""))
    if kind in ("discard", "haven", "cairn"):
        helper, price = "Wild Guess", "RR"
    land = "Mana Confluence"
    pool = {name: 12, helper: 4, land: 44}
    if kind == "enchant":
        pool.update({"Memnite": 18, land: 26})
    if kind in ("shrine", "second_spell"):
        pool.update({helper: 18, land: 30})
    opp = {
        "target": {"Shock": 30, "Mountain": 30}, "scar": {"Memnite": 30, "Island": 30},
        "blocked": {"Memnite": 30, "Island": 30}, "ability": {"Tormod's Crypt": 30, "Island": 30},
        "opponent": {"Revitalize": 30, "Plains": 30}, "shrine": {"Swamp": 30, "Murder": 30}
    }.get(kind, {"Island": 60})
    optional = {"myr", "engineer", "sky", "slide", "haven", "cairn", "life", "general", "worship"}
    with table(pool, 1, life=100, opponent=opp) as t:
        def ready(turn):
            until(t, lambda: t.seat == 1 and t.view["turn"] == turn and t.view["phase"] == "MAIN1"
                  and t.request["kind"] == "InputPassPriority" and not t.view["stackCount"])

        def other(turn):
            until(t, lambda: t.seat == 2 and t.view["turn"] == turn and t.view["phase"] == "MAIN1"
                  and t.request["kind"] == "InputPassPriority" and not t.view["stackCount"])

        for i in range(len(colors)):
            turn = 1 + 2 * i
            main(t, turn)
            t.use("hand", land)
            if i == 0 and kind in ("enchant", "merfolk", "shrine"):
                pay(t, price if kind == "merfolk" else "")
                t.use("hand", helper if kind != "enchant" else "Memnite")
                main(t, turn)
            if i == 0 and kind in ("scar", "ability"):
                other(2)
                play_other(t, "Memnite" if kind == "scar" else "Tormod's Crypt")
            if i in (0, 1) and kind == "opponent":
                other(turn + 1)
                play_other(t, "Plains")
        pay(t, colors)
        t.use("hand", name)
        assert t.view["stackItems"][0]["source"]["printingKey"] == KEYS[name]
        ready(turn)
        if kind == "shrine":
            destroy(t, helper)
            turn += 6
            ready(turn)
        elif kind == "target":
            other(turn + 1)
            play_other(t, "Mountain")
            play_other(t, "Shock")
            t.choose(key(permanent(t.own, name)))
        elif kind == "ability":
            other(turn + 1)
            t.choose(key(permanent(t.opp, "Tormod's Crypt")))
            t.choose("player:1")
        elif kind == "opponent":
            until(t, lambda: t.seat == 2 and t.view["phase"] == "MAIN1" and not t.view["stackCount"])
            play_other(t, "Revitalize")
        else:
            turn += 2
            ready(turn)
            if kind != "enchant":
                t.use("hand", land)
        if kind in ("general", "worship", "merfolk", "skald", "blocked"):
            if kind == "skald":
                pay(t, price)
                t.use("hand", helper)
                t.choose(key(permanent(t.own, name)))
                ready(turn)
            if kind == "blocked":
                other(turn + 1)
                play_other(t, "Memnite")
                ready(turn + 2)
            until(t, lambda: t.request["kind"] == "InputAttack" and t.seat == 1)
            attacker = permanent(t.own, helper if kind == "merfolk" else name)
            t.choose(f"attack:{attacker['id']}:player:2")
            t.choose("ok")
            if kind == "blocked":
                until(t, lambda: t.request["kind"] == "InputBlock")
                blocker = permanent(t.opp, "Memnite")
                t.choose(f"block:{blocker['id']}:{attacker['id']}")
                t.choose("ok")
        elif kind not in ("ability", "opponent", "target"):
            if kind == "second_spell":
                t.use("hand", helper)
                ready(turn)
            if kind == "kicker":
                turn += 2
                ready(turn)
                t.use("hand", land)
            pay(t, price)
            t.use("hand", helper)
            if kind in ("aura", "attached", "hero", "enchant"):
                t.choose(key(permanent(t.own, name if kind != "enchant" else "Memnite")))
            elif kind == "scar":
                t.choose(key(permanent(t.opp, "Memnite")))
            elif kind == "damage":
                t.choose("player:2")
            elif kind == "kicker":
                t.choose(next(k for k, v in t.options.items() if v.startswith("增幅")))
            elif kind in ("discard", "cairn", "haven"):
                t.choose(key(next(c for c in t.own["hand"] if c["name"] == land)))

        def triggered():
            return any(it["source"]["name"] == name and it["kind"] == "trigger" for it in t.view["stackItems"])
        until(t, triggered)
        for view in t.frame["views"]:
            obj, =[it for it in view["stackItems"] if it["source"]["name"] == name]
            assert obj["source"]["printingKey"] == KEYS[name] and obj["description"] == spec["trigger"]
            assert not any(c.get("token") for c in view["players"][0]["battlefield"])
        if kind in optional:
            until(t, lambda: t.request["kind"] == "InputConfirm")
            assert t.seat == 1 and "支付" in t.request["message"]
            t.choose("yes")
        until(t, lambda: not triggered())
        _, amount, tapped = spec["ops"][0]
        for view in t.frame["views"]:
            made = [c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len(made) == len({c["id"] for c in made}) == amount, (name, len(made), amount)
            for c in made:
                assert c["tokenSourcePrintingKey"] == KEYS[name] and not c["printingKey"]
                assert c["ownerSeat"] == 1 and c["tapped"] == bool(tapped)
                pt = tuple(map(int, CASES[name]["key"].split("_")[1: 3]))
                assert (c["power"], c["toughness"]) == ((1, 1) if kind == "engineer" else pt)
                if kind == "pianist":
                    assert c["name"] == "Elemental Token" and c["currentColors"] == 10
        if kind == "engineer":
            ready(turn)
            obj = next(c for c in t.own["battlefield"] if c["id"] == made[0]["id"])
            assert (obj["power"], obj["toughness"]) == (2, 2)

