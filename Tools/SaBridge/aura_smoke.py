"""Creature Auras use the existing target, stack and attachment protocol."""
from equipment_smoke import key
from land_smoke import table
from pump_smoke import resolve


def enchant(first, spell, land, text):
    with table({land: 20, "Ornithopter": 20, spell: 20}, first) as t:
        t.use("hand", land)
        for _ in range(2):
            t.use("hand", "Ornithopter")
            resolve(t)
        a, b = [c for c in t.own["battlefield"] if c["creature"]]
        card = t.use("hand", spell)
        old = t.request["requestId"]
        assert t.request["kind"] == "InputSelectTargets"
        assert t.request["abilityText"] == t.request["message"] == text
        assert set(t.options) == {"cancel", key(a), key(b)}
        t.choose(key(card), reject=True)
        t.choose("cancel")
        assert not any(c["tapped"] for c in t.own["battlefield"])
        t.choose(key(card))
        t.choose(key(a), stale=old, reject=True)
        t.choose(key(b))
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["kind"] == "spell" and item["source"]["name"] == spell
            assert view["stack"] == [text]
            target, = item["targets"]
            assert target["kind"] == "card" and target["id"] == b["id"]
        resolve(t)
        for view in t.frame["views"]:
            player = view["players"][first-1]
            field = {c["id"]: c for c in player["battlefield"]}
            assert not field[a["id"]].get("attachedByIds")
            assert field[a["id"]]["power"] == 0
            if spell == "Dead Weight":
                assert b["id"] not in field
                assert sorted(player["graveyard"]) == [spell, "Ornithopter"]
                assert len(field) == 2
            else:
                aura, = [c for c in field.values() if c["name"] == spell]
                host = field[b["id"]]
                assert aura["attachedToKind"] == "card" and aura["attachedToId"] == host["id"]
                assert host["attachedByIds"] == [aura["id"]]
                if spell == "Sky Tether":
                    assert (host["power"], host["toughness"]) == (0, 2)
                    assert host["originalKeywordDetails"] == ["FLYING"]
                    assert host["currentKeywordDetails"] == host["keywords"] == host["grantedKeywords"] == ["DEFENDER"]
                    assert field[a["id"]]["keywords"] == ["FLYING"]
                    assert "originalKeywordDetails" not in field[a["id"]]
                else:
                    assert (host["power"], host["toughness"]) == (1, 3)
                    assert host["hasStatBaseline"] and (host["basePower"], host["baseToughness"]) == (0, 2)


if __name__ == "__main__":
    for seat in (1, 2):
        enchant(seat, "Arcane Flight", "Island", "结附于生物。所结附的生物得+1/+1且具有飞行异能。")
        enchant(seat, "Dead Weight", "Swamp", "结附于生物。所结附的生物得-2/-2。")
        enchant(seat, "Sky Tether", "Plains", "结附于生物。所结附的生物具有守军异能且失去飞行异能。")
        print("PASS Aura targets, host links and lethal toughness", seat)
