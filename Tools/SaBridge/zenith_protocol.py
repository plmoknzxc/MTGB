"""Check real two-seat stack and combat windows for the frozen zenith cases."""
from dawn_response import _setup
from delta_spell_protocol import LAND, KEYS, table, pay, mana_colors
from wave_protocol import _advance
import lunar_protocol
import zenith_profiles


SUSPEND = {
    "Crashing Footfalls": (4, "Forest", 1), "Resurgent Belief": (2, "Plains", 2),
    "Living End": (3, "Swamp", 4), "Deep Dish Pizza": (2, "Island", 2),
    "Profane Tutor": (2, "Swamp", 2), "Gaea's Will": (4, "Forest", 1),
    "Glimpse of Tomorrow": (3, "Mountain", 2),
    "Hypergenesis": (3, "Forest", 3), "Restore Balance": (6, "Plains", 1),
}


def _suspended(name):
    ticks, land, lands = SUSPEND[name]
    from static_smoke import main
    with table({name:12, land:48}, 1, life=40) as t:
        for i in range(lands):
            main(t, 2*i+1)
            t.use("hand", land)
        t.use("hand", name)
        if "cancel" in t.options:
            assert f"延缓 {ticks}" in t.options["choice:0"], t.options
            t.choose("cancel")
            assert not t.own["exileCards"]
            t.use("hand", name)
            t.choose("choice:0")
        for step in range(ticks):
            t.forward(lambda: t.view["stackCount"])
            assert t.view["turn"] == 2*lands+1 + step*2
            for view in t.frame["views"]:
                ex, = view["players"][0]["exileCards"]
                assert ex["printingKey"] == KEYS[name] and ex["counters"][0]["count"] == ticks-step
            if step+1 < ticks:
                t.forward(lambda: not t.view["stackCount"])
        seen = False
        for _ in range(96):
            if any(i["kind"] == "spell" and i["source"]["printingKey"] == KEYS[name] for i in t.view["stackItems"]):
                seen = True
            if seen and not t.view["stackCount"] and t.request.get("kind") == "InputPassPriority":
                # Gaea's Will replaces its own post-resolution move to the graveyard.
                zone = {"Deep Dish Pizza": "battlefield", "Gaea's Will": "exileCards"}.get(name, "graveyardCards")
                for v in t.frame["views"]:
                    assert any(c["printingKey"] == KEYS[name] for c in v["players"][0][zone])
                return
            _advance(t)
        raise AssertionError((name,t.options))


def check(name, spec):
    if spec.get("fixture", 0) >= 34464:
        import table_profiles, table_protocol
        return table_protocol.check(name, table_profiles.cases()[name], spec)
    if spec.get("fixture", 0) >= 34403:
        import aligned_profiles, aligned_protocol
        return aligned_protocol.check(name, aligned_profiles.cases()[name], spec)
    if spec.get("fixture", 0) >= 34335:
        import merge_profiles, merge_protocol
        return merge_protocol.check(name, merge_profiles.cases()[name], spec)
    if spec.get("fixture", 0) >= 34107:
        import alchemy_profiles, alchemy_protocol
        return alchemy_protocol.check(name, alchemy_profiles.cases()[name], spec)
    if spec.get("fixture", 0) >= 33681:
        import eclipse_profiles, eclipse_protocol
        return eclipse_protocol.check(name, eclipse_profiles.cases()[name], spec)
    if spec.get("fixture", 0) >= 33390:
        import mosaic_profiles, mosaic_protocol
        row = mosaic_profiles.cases()[name]
        assert row["seq"] == spec["fixture"]
        return mosaic_protocol.check(name,row,spec)
    if spec.get("fixture", 0) >= 26442:
        import mesa_profiles, peak_profiles, spire_profiles, atlas_profiles, terra_profiles
        row = (terra_profiles if spec["fixture"] >= 33041 else atlas_profiles if spec["fixture"] >= 32685 else spire_profiles if spec["fixture"] >= 30567 else peak_profiles if spec["fixture"] >= 28572 else mesa_profiles).cases()[name]
        if spec["fixture"] >= 33041:
            import terra_protocol
            if name in SUSPEND:
                assert row["seq"] == spec["fixture"]
                return _suspended(name)
            if terra_protocol.check(name, row, spec) is not NotImplemented:
                return
        if 32685 <= spec["fixture"] < 33041:
            import atlas_protocol
            if name in atlas_protocol.CARDS:
                assert (row["seq"], row["lane"]) == (spec["fixture"], spec["lane"])
                return atlas_protocol.check(name, row)
        if spec["fixture"] >= 30567:
            import spire_spell_protocol
            if name in spire_spell_protocol.CARDS:
                assert row["seq"] == spec["fixture"]
                return spire_spell_protocol.check(name, spec)
        if spec["fixture"] >= 28572:
            import peak_protocol
            if name in peak_protocol.CARDS:
                assert row["seq"] == spec["fixture"]
                return peak_protocol.check(name, spec)
        import mesa_protocol
        if name in mesa_protocol.CARDS:
            assert row['seq'] == spec['fixture']
            return mesa_protocol.check(name, spec)
    elif spec.get("fixture", 0) >= 25101:
        import field_profiles
        row = field_profiles.cases()[name]
    elif spec.get("fixture", 0) >= 24012:
        import vale_profiles
        row = vale_profiles.cases()[name]
    elif spec.get("fixture", 0) >= 22923:
        import ridge_profiles
        row = ridge_profiles.cases()[name]
    elif spec.get("fixture", 0) >= 21834:
        import alpine_profiles
        row = alpine_profiles.cases()[name]
    elif spec.get("fixture", 0) >= 20745:
        import summit_profiles
        row = summit_profiles.cases()[name]
    elif spec.get("fixture", 0) >= 17820:
        import horizon_profiles
        row = horizon_profiles.cases()[name]
    else:
        row = zenith_profiles.cases()[name]
    assert row["seq"] == spec["fixture"]
    if name in SUSPEND:
        return _suspended(name)
    if spec["fixture"] >= 25101:
        import field_protocol
        if name in field_protocol.CARDS:
            return field_protocol.check(name,spec)
    setup = row.get("setup")
    if not setup:
        return lunar_protocol.check(name, spec)
    if setup in {"attack", "blocked"}:
        return _attack(tested=name, blocked=setup == "blocked")
    kind, foe, land, needed = {
        "shock": (14283, "Shock", "Mountain", 1),
        "response": (14218, "Runeclaw Bear", "Forest", 2),
        "combat": (14237, "Runeclaw Bear", "Forest", 2),
    }[setup]
    if name in {"Invasive Surgery", "Fierce Guardianship", "Louisoix's Sacrifice", "Flare of Duplication", "Force of Rowan", "Jace's Defeat"}:
        foe, land, needed = "Divination", "Island", 3
    if name == "Precise Redaction":
        foe, land = "Walking Corpse", "Swamp"
    if name == "Gideon's Defeat":
        foe, land, needed = "Elite Vanguard", "Plains", 1
    if name == "Teferi's Response":
        foe, land, needed = "Stone Rain", "Mountain", 3
    pool = {name: 12, "Memnite":12, LAND:36} if name in {"Spirit Flare","Repulsive Mutation"} else {name:12, LAND:48}
    with table(pool, 1, life=50, opponent={land: 36, foe: 24}) as t:
        card = next(c for c in t.own["hand"] if c["name"] == name)
        # The frozen fixture uses a representative printing. replay_printings
        # selects the exact physical variant under test through KEYS.
        assert (card["name"], card["printingKey"]) == (row["name"], KEYS[name])
        cost = mana_colors(card, 2)
        if name == "Spirit Flare":
            from aurora_protocol import _defense
            _defense(t, land_turns=4)
            original, = [c["id"] for c in t.opp["battlefield"] if c["attacking"]]
        else:
            if name == "Repulsive Mutation":
                from wave_protocol import _resolve
                _resolve(t,"Memnite",t.use("hand","Memnite"))
            original = _setup(t, kind, cost, foe, land, needed)
        pay(t, cost)
        t.use("hand", name)
        # The permanent spell has no target. Its ETB trigger targets the
        # opponent's spell only after the permanent has entered.
        entry = name in {"Ashiok's Erasure", "Fear of Impostors"}
        seen = triggered = False
        for _ in range(80):
            if name == "Repulsive Mutation" and t.options.get("choice:1") == "X = 1":
                t.choose("choice:1")
            if name in {"Double Negative", "Repulsive Mutation", "Katara's Reversal"} and not seen and f"stack:{original}" in t.options:
                t.choose(f"stack:{original}")
            if any(x["source"]["printingKey"] == KEYS[name] for x in t.view["stackItems"]):
                for v in t.frame["views"]:
                    spell, = [x for x in v["stackItems"] if x["source"]["printingKey"] == KEYS[name]]
                    if entry and spell["kind"] == "trigger":
                        assert seen and any(tgt.get("stackId") == original for tgt in spell["targets"])
                        triggered = True
                        continue
                    if name == "Observed Stasis" and spell["kind"] == "trigger":
                        assert seen
                        continue
                    assert spell["kind"] == "spell"
                    if entry:
                        assert not spell["targets"]
                        continue
                    if setup != "combat":
                        assert any(tgt.get("stackId") == original for tgt in spell["targets"])
                    elif spell["targets"]:
                        assert any(tgt.get("id") == original for tgt in spell["targets"])
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                for v in t.frame["views"]:
                    if entry:
                        assert triggered
                        assert any(c["printingKey"] == KEYS[name] for c in v["players"][0]["battlefield"])
                        zone = "exileCards" if name == "Ashiok's Erasure" else "graveyardCards"
                        assert any(c["name"] == foe for c in v["players"][1][zone])
                    else:
                        if name == "Katara's Reversal":
                            assert any(c["name"] == foe for c in v["players"][1]["graveyardCards"])
                        zone = "battlefield" if name == "Observed Stasis" else "graveyardCards"
                        assert any(c["printingKey"] == KEYS[name] for c in v["players"][0][zone])
                return
            _advance(t)
        raise AssertionError((name, t.options))


def _attack(tested, blocked):
    from static_smoke import main
    from aurora_protocol import _resolve, play_other
    with table({tested: 12, "Memnite": 12, LAND: 36}, 1, life=50, opponent={"Memnite":60}) as t:
        for turn in (1, 3, 5, 7):
            main(t, turn)
            t.use("hand", LAND)
            if turn == 1:
                _resolve(t, "Memnite", t.use("hand", "Memnite"))
                t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
                play_other(t,"Memnite")
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        if blocked:
            t.forward(lambda: t.request["kind"] == "InputBlock")
            t.choose(next(k for k in t.options if k.startswith("block:")))
            t.choose("ok")
        t.forward(lambda: t.seat == 1)
        attacking, = [c["id"] for c in t.own["battlefield"] if c["attacking"]]
        opposing, = [c["id"] for c in t.opp["battlefield"] if c["name"]=="Memnite"]
        pay(t, {"Ride Down":"RW","Tears of Rage":"GGRR","Duelist's Flame":"GGRR"}[tested])
        t.use("hand",tested)
        seen = False
        for _ in range(64):
            if any(i["source"]["printingKey"] == KEYS[tested] for i in t.view["stackItems"]):
                for v in t.frame["views"]:
                    item, = [i for i in v["stackItems"] if i["source"]["printingKey"] == KEYS[tested]]
                    assert item["kind"] == "spell"
                    if blocked:
                        expected = opposing if tested == "Ride Down" else attacking
                        assert any(o.get("id") == expected for o in item["targets"])
                seen = True
            elif seen and not t.view["stackCount"] and t.request["kind"] == "InputPassPriority":
                for v in t.frame["views"]:
                    assert any(c["printingKey"] == KEYS[tested] for c in v["players"][0]["graveyardCards"])
                return
            _advance(t)
        raise AssertionError((tested,t.options))
