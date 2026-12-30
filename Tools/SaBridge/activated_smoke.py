"""Check sacrifice costs, targets and responses through both seats' SA snapshots."""
from collections import Counter

from land_smoke import KEYS, table
from static_smoke import main, permanent

CRYPT = "Tormod's Crypt"
KEEPER = "Tormod's Cryptkeeper"
JAR = "Welding Jar"
MILL = "Tome Scour"
BEAR = "Grizzly Bears"


def key(card):
    return "card:" + str(card["id"])


def activate(t, name, effect, options, target):
    before = t.view["players"]
    source = t.use("battlefield", name)
    pick = t.request
    assert pick["kind"] == "InputSelectTargets" and pick["abilityKind"] == "ability"
    assert pick["sourceCardId"] == source["id"] and pick["sourceCard"] == source
    assert pick["minCount"] == pick["maxCount"] == 1 and effect in pick["abilityText"]
    assert "牺牲" in pick["abilityText"] and ("{T}" in pick["abilityText"]) == (name != JAR)
    assert set(t.options) == options | {"cancel"}, t.options
    assert t.view["players"] == before
    t.choose("player:3", reject=True)
    t.choose("cancel")
    assert t.view["players"] == before and t.request["kind"] == "InputPassPriority"
    assert t.use("battlefield", name) == source
    t.choose(target, stale=pick["requestId"], reject=True)
    t.choose(target)
    assert "undo-mana" not in t.options
    assert t.own["graveyard"].count(name) == before[t.first - 1]["graveyard"].count(name) + 1
    for view in t.frame["views"]:
        actor = view["players"][t.first - 1]
        assert all(c["id"] != source["id"] for c in actor["battlefield"])
        assert any(c["printingKey"] == KEYS[name] and c["id"] != source["id"] for c in actor["graveyardCards"])
        ability = view["stackItems"][0]
        assert ability["kind"] == "ability" and ability["controllerSeat"] == t.first
        assert ability["source"]["id"] == source["id"]
        assert ability["source"]["printingKey"] == KEYS[name] and effect in ability["description"]
        arrow, = ability["targets"]
        assert arrow["kind"] + ":" + str(arrow["id"]) == target
        if arrow["kind"] == "player":
            assert arrow["playerSeat"] == arrow["id"]
        elif target == key(source):
            assert arrow["leftZone"] and "card" not in arrow
        else:
            assert arrow["card"] == next(o["card"] for o in pick["options"] if o["id"] == target)


def crypt(first, own):
    with table({CRYPT: 15, "Island": 25, MILL: 20}, first, opponent={BEAR: 60}) as t:
        t.use("hand", "Island")
        t.use("hand", CRYPT)
        main(t, 1)
        t.use("hand", MILL)
        t.choose(f"player:{3-first}")
        main(t, 1)
        assert t.own["graveyard"] == [MILL] and t.opp["graveyard"] == [BEAR] * 5
        target = first if own else 3-first
        activate(t, CRYPT, "放逐", {"player:1", "player:2"}, f"player:{target}")
        # The Crypt is already in the graveyard before either player passes.
        assert Counter(t.own["graveyard"]) == Counter([MILL, CRYPT]) and not t.opp["exileCards"]
        main(t, 1)
        for player, names, affected in ((t.own, [MILL, CRYPT], own), (t.opp, [BEAR] * 5, not own)):
            assert Counter(player["graveyard"]) == Counter([] if affected else names)
            assert Counter(c["printingKey"] for c in player["exileCards"]) == Counter(
                KEYS[n] for n in names if affected)


def crypt_bot(first):
    with table({"Island": 40, MILL: 20}, first, opponent={CRYPT: 60}, ai=True) as t:
        t.use("hand", "Island")
        main(t, 3)
        assert not t.opp["graveyard"] and permanent(t.opp, CRYPT)
        t.use("hand", MILL)
        t.choose(f"player:{first}")
        t.forward(lambda: t.view["turn"] > 3 or any(item["kind"] == "ability" for item in t.view["stackItems"]))
        ability, = t.view["stackItems"]
        assert ability["source"]["name"] == CRYPT and ability["targets"][0]["playerSeat"] == first
        main(t, 3)
        assert t.opp["graveyard"] == [CRYPT] and t.own["exileCount"] == 6


def keeper(first):
    with table({"Island": 38, KEEPER: 22}, first) as t:
        for turn in (1, 3, 5):
            main(t, turn)
            t.use("hand", "Island")
        t.use("hand", KEEPER)
        main(t, 5)
        source = permanent(t.own, KEEPER)
        assert source["summoningSick"] and key(source) not in t.options
        main(t, 7)
        assert key(source) in t.options
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        attacker = permanent(t.own, KEEPER)
        assert "VIGILANCE" in attacker["keywords"] and attacker["attacking"] and not attacker["tapped"]
        activate(t, KEEPER, "放逐", {"player:1", "player:2"}, f"player:{first}")
        t.forward(lambda: t.view["turn"] == 7 and t.view["phase"] == "MAIN2")
        assert t.opp["life"] == 20 and not t.own["graveyard"]
        assert [c["name"] for c in t.own["exileCards"]] == [KEEPER]


def jar(first, own):
    # Seed 819. Start with two copies of each spell and land plus one Memnite.
    count = 14 if first == 1 else 5
    pool = {JAR: 15, "Memnite": count, "Mountain": 25 - count, "Smelt": 20}
    with table(pool, first, opponent={"Memnite": 60}) as t:
        t.use("hand", "Mountain")
        for name in (JAR, "Memnite"):
            t.use("hand", name)
            main(t, 1)
        # Both sides control the same printed artifact. Only one should be protected.
        t.forward(lambda: t.seat == 3-first and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
        t.choose(key(t.frame["views"][2-first]["players"][2-first]["hand"][0]))
        main(t, 3)
        t.use("hand", "Mountain")
        target = permanent(t.own if own else t.opp, "Memnite")
        t.use("hand", "Smelt")
        t.choose(key(target))
        options = {key(permanent(t.own, JAR)), key(permanent(t.own, "Memnite")),
                   key(permanent(t.opp, "Memnite"))}
        activate(t, JAR, "重生", options, key(target))
        assert t.view["stackItems"][1]["targets"][0]["id"] == target["id"]
        main(t, 3)
        saved = permanent(t.own if own else t.opp, "Memnite")
        assert saved["id"] == target["id"] and saved["tapped"]
        untouched = permanent(t.opp if own else t.own, "Memnite")
        assert not untouched["tapped"]
        # Use a second Jar on itself. Paying the cost invalidates that target.
        t.use("hand", JAR)
        main(t, 3)
        source = permanent(t.own, JAR)
        activate(t, JAR, "重生", {key(source), key(saved), key(untouched)}, key(source))
        main(t, 3)
        assert t.own["graveyard"].count(JAR) == 2
        # Regeneration prevented exactly one destruction this turn.
        t.use("hand", "Smelt")
        t.choose(key(saved))
        main(t, 3)
        assert "Memnite" in (t.own if own else t.opp)["graveyard"]
        assert untouched == permanent(t.opp if own else t.own, "Memnite")


def jar_bot(first):
    pool = {"Island": 15, "Mountain": 14, "Smelt": 11, "Unsummon": 20}
    with table(pool, first, opponent={JAR: 30, "Memnite": 30}, ai=True) as t:
        t.use("hand", "Island")
        main(t, 3)
        assert sum(c["name"] == JAR for c in t.opp["battlefield"]) >= 2
        t.use("hand", "Mountain")
        # The bot must not waste protection on a bounce spell.
        bounced = permanent(t.opp, "Memnite")
        t.use("hand", "Unsummon")
        t.choose(key(bounced))
        main(t, 3)
        assert not t.opp["graveyard"] and bounced not in t.opp["battlefield"]
        saved = permanent(t.opp, "Memnite")
        t.use("hand", "Smelt")
        t.choose(key(saved))
        main(t, 3)
        assert t.opp["graveyard"] == [JAR]
        assert any(c["id"] == saved["id"] and c["tapped"] for c in t.opp["battlefield"])


if __name__ == "__main__":
    for seat in (1, 2):
        for own_target in (True, False):
            crypt(seat, own_target)
            jar(seat, own_target)
        keeper(seat)
        crypt_bot(seat)
        jar_bot(seat)
        print("PASS sacrifice targets, cancellation, stack, exile, regeneration and AI", seat)
