"""Play from a real opening hand. Check both seats' stack identity and final zone."""
from evasion_smoke import play_other
from land_smoke import KEYS, table
from wave_protocol import _advance, _mana

_ALLY = {"A Little Chat", "Abzan Advantage", "Aerial Formation", "Ajani's Influence", "Ajani's Presence",
         "Altar of Bone", "Barkshell Blessing", "Blood for Bones", "Boomerang Basics",
         "Charge the Sanctum", "Collision Course", "Compleat Devotion", "Mizzium Skin",
         "Mobilize", "Multiversal Incursion", "Now for Wrath, Now for Ruin!", "Pinion Feast",
         "Ranger's Firebrand", "Resistance Reunited", "Stirring Address", "The Black Breath",
         "Vitalize", "Weapon Surge"}
_EXILED = {"Bond of Insight", "Shreds of Sanity"}


def main(t, turn):
    # Decline incidental miracle offers on the way to a full-price hand cast.
    for _ in range(80):
        if (t.seat == 1 and t.view["turn"] == turn and t.view["phase"] == "MAIN1"
                and t.request["kind"] == "InputPassPriority" and not t.view["stackCount"]):
            return
        if t.options.get("choice:1") == "否":
            t.choose("choice:1")
        elif "no" in t.options:
            t.choose("no")
        else:
            _advance(t)
    raise AssertionError((turn, t.options))


def _outburst(name):
    from pipeline_smoke import pay
    land = "Mana Confluence"
    with table({name: 12, land: 48}, 1, life=40) as t:
        for turn in (1, 3):
            main(t, turn)
            t.use("hand", land)
        main(t, 5)
        pay(t, ["R", "U"])
        t.use("hand", name)
        assert "choice:0" not in t.options and "珍宝" in t.options["choice:1"]
        t.choose("choice:1")
        for view in t.frame["views"]:
            item = view["stackItems"][-1]
            assert item["kind"] == "ability" and item["source"]["printingKey"] == KEYS[name]
            assert name in view["players"][0]["graveyard"]
        main(t, 5)
        for view in t.frame["views"]:
            assert sum("Treasure" in c["name"] for c in view["players"][0]["battlefield"]) == 1


def _forecast(name):
    from pipeline_smoke import pay
    land = "Mana Confluence"
    with table({name: 10, "Memnite": 6, land: 44}, 1, life=40) as t:
        for turn in range(1,13,2):
            main(t,turn)
            t.use("hand",land)
        t.forward(lambda: t.seat==1 and t.request["kind"]=="InputSelectCardsFromList")
        body=next(c for c in t.own["hand"] if c["name"]=="Memnite")
        t.choose(f"card:{body['id']}")
        t.forward(lambda: t.seat==1 and t.view["phase"]=="UPKEEP" and t.view["turn"]%2==1)
        assert "Memnite" in t.own["graveyard"]
        pay(t,["W"]*6)
        card=t.use("hand",name)
        assert "预报" in t.request["message"]
        target=next(c for c in t.own["graveyardCards"] if c["name"]=="Memnite")
        t.choose(f"card:{target['id']}")
        assert t.seat == 2 and [v["id"] for v in t.request["previewCards"]] == [card["id"]]
        for view in t.frame["views"]:
            item=view["stackItems"][-1]
            assert item["kind"]=="ability" and item["source"]["printingKey"]==KEYS[name]
        main(t,t.view["turn"])
        assert any(c["id"]==card["id"] for c in t.own["hand"])
        assert any(c["name"]=="Memnite" for c in t.own["battlefield"])


def _splice(name):
    from pipeline_smoke import pay
    vortex = name == "Consuming Vortex"
    land = "Mana Confluence" if vortex else "Mountain"
    ritual = "Desperate Ritual"
    with table({land: 29, name: 11, ritual: 10, "Ornithopter": 10}, 1) as t:
        for turn in range(1, 48, 2):
            main(t, turn)
            held = {c["name"] for c in t.own["hand"]}
            if land in held:
                t.use("hand", land)
            if {name, ritual, "Ornithopter"} <= held and len(t.own["battlefield"]) >= (6 if vortex else 3):
                break
        else:
            raise AssertionError(name)
        t.use("hand", "Ornithopter")
        main(t, turn)
        if vortex:
            pay(t, ["U", "R", "R", "R", "R", "R"])
        body = next(c for c in t.own["battlefield"] if c["name"] == "Ornithopter")
        extra = next(c for c in t.own["hand"] if c["name"] == name)
        key = f"card:{extra['id']}"
        t.use("hand", ritual)
        assert ("{3}{U}" if vortex else "牺牲两座山脉") in t.request["message"], t.options
        t.choose(key)
        t.choose("ok")
        assert t.request["kind"] == "InputSelectTargets"
        t.choose("player:2", reject=True)
        t.choose(f"card:{body['id']}")
        t.choose("ok")
        if not vortex:
            mountains = [c["id"] for c in t.own["battlefield"] if c["name"] == land]
            t.choose(f"card:{body['id']}", reject=True)
            for mountain in mountains[-2:]:
                assert "ok" not in t.options
                t.choose(f"card:{mountain}")
            t.choose("ok")
            assert t.own["graveyard"].count(land) == 2
            assert [c["id"] for c in t.own["battlefield"] if c["name"] == land] == mountains[:-2]
        assert t.seat == 2 and key not in t.options
        assert [c["id"] for c in t.request["previewCards"]] == [extra["id"]]
        t.choose("confirm-cards")
        before = sum(c["name"] == "Ornithopter" for c in t.own["hand"])
        main(t, turn)
        assert any(c["id"] == extra["id"] for c in t.own["hand"])
        assert all(c["id"] != body["id"] for c in t.own["battlefield"])
        if vortex:
            assert sum(c["name"] == "Ornithopter" for c in t.own["hand"]) == before + 1
        else:
            assert "Ornithopter" in t.own["graveyard"]


def check(name, spec):
    import brook_profiles
    from pipeline_smoke import pay
    row = brook_profiles.cases()[name]
    assert (spec["fixture"], spec["lane"]) == (row["seq"], "spell")
    if name in ("Consuming Vortex", "Torrent of Stone"):
        _splice(name)
    if name == "Creative Outburst":
        _outburst(name)
    if name == "Proclamation of Rebirth":
        _forecast(name)
    land = "Mana Confluence"
    pool = {name: 10, "Memnite": 6, land: 44} if name in _ALLY else {name: 12, land: 48}
    opponent = "Island" if name == "Thermokarst" else "Ornithopter"
    other = {opponent: 60}
    if name in {"Scour", "Thraben Exorcism"}:
        opponent = "Glorious Anthem"
        other = {"Plains": 36, opponent: 24}
    with table(pool, 1, life=40, opponent=other) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        assert card["printingKey"] == KEYS[name]
        if name in _ALLY:
            t.use("hand", "Memnite")
            main(t, 1)
        colors = _mana(card)
        if name == "Betrayer's Bargain":
            colors += ["G", "G"]
        if name in {"Train of Thought","Vacuumelt"}:
            colors *= 2
        turns = max(3, len(colors)) if opponent == "Glorious Anthem" else len(colors)
        for i in range(turns):
            main(t, 2*i + 1)
            t.use("hand", land)
            t.forward(lambda: t.seat == 2 and t.view["turn"] == 2*i+2 and t.view["phase"] == "MAIN1")
            if opponent == "Glorious Anthem":
                play_other(t, "Plains")
            if i + 1 == turns:
                play_other(t, opponent)
        if name == "Temporary Insanity":
            # After the next draw, keep the source and discard a land for the power threshold.
            t.forward(lambda: t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList")
            discard = next(c for c in t.own["hand"] if c["name"] == land)
            t.choose(f"card:{discard['id']}")
            turns = (t.view["turn"] + 1) // 2
        main(t, 2*turns + 1)
        if name == "Temporary Insanity":
            assert land in t.own["graveyard"]
        pay(t, colors)
        assert t.use("hand", name)["id"] == card["id"]
        if name in {"Train of Thought","Vacuumelt"}:
            assert "复制次数" in t.request["message"] and t.options["choice:1"] == "1"
            t.choose("choice:1")
        if name == "A Little Chat":
            assert "催命" in t.options["choice:1"]
            t.choose("choice:1")
            body = next(c for c in t.own["battlefield"] if c["name"]=="Memnite")
            t.choose(f"card:{body['id']}")
            t.choose("ok")
            assert "Memnite" in t.own["graveyard"]
            before = t.own["handCount"]
        ordered = []
        seen = False
        for _ in range(96):
            if any(s["source"]["name"] == name and s["kind"] == "spell" for s in t.view["stackItems"]):
                for view in t.frame["views"]:
                    assert any(s["kind"] == "spell" and s["source"]["printingKey"] == KEYS[name]
                               for s in view["stackItems"])
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                if name == "A Little Chat":
                    assert t.own["handCount"] == before+2
                if name=="Ransack":
                    assert len(set(ordered))==5
                if name=="Temporary Insanity":
                    assert any(c["name"]==opponent for c in t.own["battlefield"])
                for view in t.frame["views"]:
                    player = view["players"][0]
                    if name in _EXILED:
                        assert any(c["printingKey"] == KEYS[name] for c in player["exileCards"])
                    else:
                        assert name in player["graveyard"]
                return
            if name=="Ransack" and t.request["kind"]=="Scry" and len(ordered)<5:
                assert t.seat==1 and t.request["remainingCount"]==5-len(ordered)
                prefix="scry-bottom:" if len(ordered)<2 else "scry-top:"
                option=next(v for v in t.request["options"] if v["id"].startswith(prefix))
                assert option["card"]["name"]==opponent
                ordered.append(option["card"]["id"])
                t.choose(option["id"])
            else:
                _advance(t)
        raise AssertionError((name, t.request["kind"], t.options))
