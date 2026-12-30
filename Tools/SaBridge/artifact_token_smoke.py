"""Artifact tokens use the existing priority, color, undo and stack wire requests."""
from catalog import artifact_token_family
from counter_smoke import main
from land_smoke import table, KEYS
from token_smoke import play, tokens


def guard():
    script = ('Name:Clue Token\nManaCost:no cost\nColors:colorless\nTypes:Artifact Clue\n'
              'A:AB$ Draw | Cost$ 2 Sac<1/CARDNAME> | NumCards$ 1 | SpellDescription$ Draw a card.\n'
              'Oracle:{2}, Sacrifice this token: Draw a card.')
    text = ('Name:Test\nManaCost:W\nTypes:Creature Human\nPT:1/2\n'
            'T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | '
            'Execute$ TrigInvestigate | TriggerDescription$ When this creature enters, investigate.\n'
            'SVar:TrigInvestigate:DB$ Investigate\nOracle:When this creature enters, investigate.')
    assert artifact_token_family(text, {"c_a_clue_draw":script})
    for changed in ("", script.replace("Cost$ 2", "Cost$ 1"), script.replace("NumCards$ 1", "NumCards$ 2")):
        assert not artifact_token_family(text, {"c_a_clue_draw":changed})
    for changed in (text.replace("DB$ Investigate", "DB$ Draw"), text.replace("Card.Self", "Creature"),
                    text.replace("Oracle:", "K:Flash\nOracle:"), text.replace("investigate.", "draw a card.")):
        assert not artifact_token_family(changed, {"c_a_clue_draw":script})


def produce(t, source, land, n):
    play(t, source, land, n)
    t.forward(lambda: not t.view["stackCount"])
    c, = tokens(t.own)
    assert c["tokenSourcePrintingKey"] == KEYS[source] and not c["printingKey"]
    assert c["stackableSupport"] and not c["creature"] and not c["summoningSick"]
    assert "牺牲" in c["currentRules"]
    return "card:"+str(c["id"])


def treasure(first):
    with table({"Mountain":30,"Wily Goblin":30}, first) as t:
        key = produce(t, "Wily Goblin", "Mountain", 2)
        before = t.own
        t.choose(key)
        t.choose("cancel")
        assert t.own == before
        for i, color in enumerate("WUBRG"):
            t.choose(key)
            t.color(color)
            assert not tokens(t.own) and not t.view["stackCount"]
            assert t.own["manaPool"][i] == sum(t.own["manaPool"]) == 1
            t.choose("undo-mana")
            assert t.own == before
        main(t, 5)
        t.use("battlefield", "Mountain")
        t.choose(key)
        t.color("R")
        t.use("hand", "Wily Goblin")
        assert not tokens(t.own) and "undo-mana" not in t.options
        t.choose("undo-mana", reject=True)


def sacrifice(first, source, land, n, food):
    with table({land:36,source:24}, first) as t:
        key = produce(t, source, land, n)
        assert key not in t.options
        main(t, 2*n+1)
        if not food:
            assert key not in t.options
            t.use("hand", land)
        size = len(t.own["hand"])
        t.choose(key)
        assert not tokens(t.own)
        effect = "你获得3点生命。" if food else "抓一张牌。"
        for v in t.frame["views"]:
            entry, = v["stackItems"]
            assert entry["kind"] == "ability" and entry["description"] == effect
            assert entry["source"]["token"] and entry["source"]["zone"] == "Battlefield"
        assert t.own["life"] == 20 and len(t.own["hand"]) == size
        t.forward(lambda: not t.view["stackCount"])
        assert t.own["life"] == (23 if food else 20)
        assert len(t.own["hand"]) == size + (0 if food else 1)


if __name__ == "__main__":
    guard()
    with table({"Mountain":30, "Wily Goblin":15, "Savannah Lions":15}, 1) as t:
        produce(t, "Wily Goblin", "Mountain", 2)
        assert all(c["tapped"] for c in t.own["battlefield"] if c["land"])
        t.use("hand", "Savannah Lions")
        assert not tokens(t.own) and t.view["stackCount"] == 1
        assert "undo-mana" not in t.options
    for seat in (1, 2):
        with table({"Island":60}, seat, opponent={"Thraben Inspector":24, "Plains":36}, ai=True) as t:
            main(t, 7)
            assert t.opp["libraryCount"] < 50  # Extra draw from a Clue
        with table({"Island":60}, seat, opponent={"Fierce Witchstalker":24, "Forest":36}, ai=True) as t:
            main(t, 11)
            assert t.opp["life"] == 23
        treasure(seat)
        sacrifice(seat, "Thraben Inspector", "Plains", 1, False)
        sacrifice(seat, "Fierce Witchstalker", "Forest", 4, True)
    print("SA artifact tokens: five colors, undo, Clue, Food and both stack views passed")
