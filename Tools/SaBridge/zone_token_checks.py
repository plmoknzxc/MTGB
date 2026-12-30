"""Replay zone-trigger conditions through ordinary MTGB actions on both seats."""
from land_smoke import KEYS, table
from static_smoke import main, permanent
from frontier_checks import key, until
from evasion_smoke import play_other
from token_events import CASES


def check(name, spec, colors):
    from token_event_checks import destroy
    from pipeline_smoke import pay
    kind = spec["target"].removeprefix("zone_")
    helper = {"power": "Giant Growth", "modified": "Snakeskin Veil",
              "enchantment": "Pacifism", "library": "Shock"}.get(kind, "Memnite")
    land = "Selesnya Guildgate" if kind == "gates" else "Mana Confluence"
    pool = {name: 12, helper: 4, land: 44}
    if kind == "servant":
        pool = {name: 18, land: 42}
    if kind == "tomb":
        pool = {name: 12, helper: 4, "Raise Dead": 18, land: 26}
    if kind == "twins":
        pool = {name: 12, helper: 18, land: 30}
    opp = {"Swamp": 30, "Murder": 30}
    if kind == "enchantment":
        opp = {"Forest": 30, "Naturalize": 30}
    elif kind == "library":
        opp = {"Plains": 30, "Memnite": 30}
    with table(pool, 1, life=100, opponent=opp) as t:
        def ready(turn, phase="MAIN1"):
            until(t, lambda: t.view["turn"] == turn and t.seat == 1 and
                  t.view["phase"] == phase and not t.view["stackCount"] and
                  t.request["kind"] == "InputPassPriority")

        def other(turn):
            until(t, lambda: t.view["turn"] == turn and t.seat == 2
                  and t.view["phase"] == "MAIN1" and not t.view["stackCount"])

        def attack(card):
            until(t, lambda: t.request["kind"] == "InputAttack" and t.seat == 1)
            t.choose(f"attack:{card['id']}:player:2")
            t.choose("ok")

        phase = "MAIN1"
        for i in range(len(colors)+int(kind in ("jedit", "modified", "gates"))):
            turn = 1 + i * 2
            main(t, turn)
            t.use("hand", land)
            if not i and kind in ("tapped", "lost", "morbid", "revolt", "twins", "souls", "tomb", "decayed"):
                for _ in range(2 if kind == "twins" else 1):
                    t.use("hand", helper)
                    main(t, turn)
            if not i and kind == "library":
                other(2)
                play_other(t, "Memnite")
        if kind in ("lost", "tapped"):
            attack(permanent(t.own, helper))
            phase = "MAIN2"
            ready(turn, phase)
        if kind in ("morbid", "revolt"):
            destroy(t, helper, True)
            turn += 6
            ready(turn)
        if kind == "library":
            turn += 2
            ready(turn)
            t.use("hand", land)
        if kind != "gates":
            pay(t, colors)
        t.use("hand", name)
        assert t.view["stackItems"][0]["source"]["printingKey"] == KEYS[name]
        if kind in ("land", "stone", "seed", "chamber", "library", "enchantment"):
            ready(turn+2)
            if kind == "chamber":
                t.use("hand", helper)
            elif kind in ("library","enchantment"):
                pay(t, "R" if kind == "library" else "WG")
                t.use("hand", helper)
                t.choose(key(permanent(t.opp, "Memnite") if kind == "library" else permanent(t.own, name)))
                if kind == "enchantment":
                    for offset in (3, 5):
                        other(turn+offset)
                        play_other(t, "Forest")
                    play_other(t, "Naturalize")
                    t.choose(key(permanent(t.own, helper)))
            else:
                t.use("hand", land)
        elif kind in ("power","last","death","scion","modified","fungus","combat","cleric",
                      "human","minotaur","decayed","zubera","souls","servant","tomb"):
            ready(turn)
            if kind == "modified":
                pay(t, "G")
                t.use("hand", helper)
                t.choose(key(permanent(t.own, name)))
                ready(turn)
            if kind == "combat":
                for offset in (1, 3, 5):
                    other(turn+offset)
                    play_other(t, "Swamp")
                until(t, lambda: t.seat == 2 and "COMBAT" in t.view["phase"])
                play_other(t, "Murder")
                t.choose(key(permanent(t.own, name)))
            else:
                destroy(t, helper if kind in ("souls","tomb","decayed") else name)
            if kind == "power":
                until(t, lambda: t.seat == 1 and t.request["kind"]=="InputPassPriority")
                pay(t, "G")
                t.use("hand", helper)
                t.choose(key(permanent(t.own, name)))
            if kind in ("servant", "tomb"):
                ready(turn+6)
                pay(t, colors if kind == "servant" else "B")
                t.use("hand", name if kind == "servant" else "Raise Dead")
                if kind == "tomb":
                    t.choose(key(next(c for c in t.own["graveyardCards"] if c["name"]==helper)))

        def triggered():
            return any(it["source"]["name"] == name and it["kind"] == "trigger"
                       for it in t.view["stackItems"])
        until(t, triggered)
        for view in t.frame["views"]:
            obj, = view["stackItems"]
            assert obj["source"]["printingKey"] == KEYS[name]
            assert obj["description"] == spec["trigger"], obj["description"]
            assert not any(c.get("token") for c in view["players"][0]["battlefield"])
        if kind in ("jedit", "library", "stone"):
            until(t,lambda: t.request["kind"]=="InputConfirm")
            assert t.seat == 1 and "支付" in t.request["message"]
            t.choose("yes")
        until(t,lambda: not triggered())
        _, amount, tapped = spec["ops"][0]
        for view in t.frame["views"]:
            made = [c for c in view["players"][0]["battlefield"] if c.get("token")]
            assert len(made) == len({c["id"] for c in made}) == amount, (name,len(made),amount)
            for c in made:
                assert c["tokenSourcePrintingKey"]==KEYS[name] and not c["printingKey"], c
                assert c["ownerSeat"]==1 and c["tapped"]==bool(tapped)
                assert not c["attacking"]
                if kind == "planet":
                    assert c["land"] and not c["creature"] and "法术力" in c["currentRules"]
                else:
                    assert (c["power"],c["toughness"]) == tuple(map(int,CASES[name]["key"].split("_")[1:3]))
        if kind in ("stone","decayed"):
            if kind == "decayed":
                ready(turn+6)
                attack(made[0])
            until(t, lambda: t.view["stackCount"])
            item, = t.view["stackItems"]
            assert ("放逐" if kind=="stone" else "牺牲") in item["description"], item["description"]
            until(t, lambda: not t.view["stackCount"])
            assert not any(c.get("token") for c in t.own["battlefield"])
