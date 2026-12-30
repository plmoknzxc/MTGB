"""Check real SA tokens in both MTGB seat views and in existing combat requests."""
from catalog import token_family
from counter_smoke import main, cast_from_hand
from land_smoke import table, KEYS

ALARM = "Raise the Alarm"
KNIGHT = "Attended Knight"
THOPTER = "Aviation Pioneer"


def catalog_guards():
    script = ("Name:Soldier Token\nManaCost:no cost\nColors:white\n"
              "Types:Creature Soldier\nPT:1/1\nOracle:")
    text = ("Name:Test\nManaCost:1 W\nTypes:Instant\nA:SP$ Token | TokenAmount$ 2 | "
            "TokenScript$ test | TokenOwner$ You | SpellDescription$ Create two 1/1 white Soldier "
            "creature tokens.\nOracle:Create two 1/1 white Soldier creature tokens.")
    assert token_family(text, {"test":script})
    assert not token_family(text, {})
    for changed in (script.replace("1/1", "2/2"), script.replace("white", "blue"),
                    script.replace("Oracle:", "K:Flying\nOracle:Flying"),
                    script.replace("Oracle:", "A:AB$ Draw | Cost$ T\nOracle:")):
        assert not token_family(text, {"test":changed})
    for changed in (text.replace("Amount$ 2", "Amount$ 3"), text.replace("You", "Opponent"),
                    text.replace("You", "You | TokenTapped$ True"), text.replace("two", "three")):
        assert not token_family(changed, {"test":script})


def tokens(p):
    return [c for c in p["battlefield"] if c.get("token")]


def play(t, source, land, lands):
    for turn in range(1, 2*lands):
        main(t, turn)
        cast_from_hand(t, land if turn%2 else "Island")
    cast_from_hand(t, source)
    if source != ALARM:
        t.forward(lambda: t.view["stackCount"] and t.view["stackItems"][0]["kind"] == "trigger")
    entry, = t.view["stackItems"]
    assert "派出" in entry["description"] and entry["source"]["name"] == source
    assert not tokens(t.own)


def check(t, source, name, colors, count):
    t.forward(lambda: not t.view["stackCount"])
    cards = tokens(t.own)
    assert len(cards) == count == len({c["id"] for c in cards})
    for c in cards:
        assert c["tokenSourcePrintingKey"] == KEYS[source] and not c["printingKey"]
        assert c["currentColors"] == colors and c["name"] == name+" Token"
        assert c["creature"] and c["summoningSick"] and not c["manaCost"]
        assert c["power"] == c["toughness"] == 1
    return [c["id"] for c in cards]


def attack(first):
    with table({"Plains": 30, ALARM: 30}, first) as t:
        play(t, ALARM, "Plains", 2)
        a,b = check(t, ALARM, "Soldier", 1, 2)
        t.forward(lambda: t.request["kind"] == "InputAttack" and t.seat == first)
        assert t.view["turn"] == 5
        target = 3-first
        for id_ in (a,b):
            assert f"attack:{id_}:player:{target}" in t.options
        t.choose(f"attack:{b}:player:{target}")
        assert [c["id"] for c in tokens(t.own) if c["attacking"]] == [b]
        assert not any(c["attacking"] for c in tokens(t.frame["views"][target-1]["players"][first-1]))
        t.choose("ok")
        main(t,6)
        assert t.opp["life"] == 19


def respond(first):
    for source, land, name, mask in [(KNIGHT, "Plains", "Soldier", 1), (THOPTER, "Island", "Thopter", 0)]:
        with table({land: 30, source: 30}, first, opponent={"Island": 30, "Unsummon": 30}) as t:
            play(t, source, land, 3)
            host = next(c for c in t.own["battlefield"] if c["name"] == source)
            t.forward(lambda: t.seat != first)
            cast_from_hand(t, "Unsummon")
            t.choose("card:"+str(host["id"]))
            id_, = check(t, source, name, mask, 1)
            token, = tokens(t.own)
            if source == THOPTER:
                assert "FLYING" in token["keywords"] and "飞行" in token["currentRules"]
            t.forward(lambda: t.seat != first)
            cast_from_hand(t, "Unsummon")
            assert t.options["card:"+str(id_)] in ("士兵", "振翼机")
            t.choose("card:"+str(id_))
            target, = t.view["stackItems"][0]["targets"]
            assert target["card"] == token
            hand = t.own["handCount"]
            t.forward(lambda: not t.view["stackCount"])
            assert not tokens(t.own) and t.own["handCount"] == hand


def suppress_entry(first):
    with table({"Plains":30, KNIGHT:30}, first, opponent={"Island":30, "Torpor Orb":30}) as t:
        for turn in range(1, 6):
            main(t, turn)
            cast_from_hand(t, "Plains" if turn%2 else "Island")
            if turn == 4:
                cast_from_hand(t, "Torpor Orb")
        cast_from_hand(t, KNIGHT)
        t.forward(lambda: not t.view["stackCount"])
        assert any(c["name"] == KNIGHT for c in t.own["battlefield"])
        assert not tokens(t.own)


def block_bot(first):
    deck = {"Plains":30, ALARM:30}
    with table(deck, first, opponent=deck, ai=True) as t:
        for turn in (1, 3):
            main(t, turn)
            t.use("hand", "Plains")
        t.use("hand", ALARM)
        t.forward(lambda: t.request["kind"] == "InputBlock")
        attackers = [c["id"] for c in tokens(t.opp) if c["attacking"]]
        blockers = [c["id"] for c in tokens(t.own)]
        assert len(blockers) == len(attackers) == 2
        for b, a in zip(blockers, attackers):
            t.choose(f"block:{b}:{a}")
        assert {c["id"]:c["blockedAttackerIds"] for c in tokens(t.own)} == {
            b:[a] for b,a in zip(blockers, attackers)}
        t.choose("ok")
        t.forward(lambda: not tokens(t.own))
        assert t.own["life"] == 20
        assert not set(attackers).intersection(c["id"] for c in tokens(t.opp))
        assert t.own["graveyard"] == [ALARM]


if __name__ == "__main__":
    catalog_guards()
    for seat in (1, 2):
        attack(seat)
        respond(seat)
        suppress_entry(seat)
        block_bot(seat)
        print("PASS tokens, attacks, source removal, target identity, bounce, ETB suppression and AI combat", seat)
