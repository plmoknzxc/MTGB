"""Play through the counterspell prompt and cantrip targets over the room protocol."""
from land_smoke import table


def cast_from_hand(t, name):
    hand = t.frame["views"][t.seat - 1]["players"][t.seat - 1]["hand"]
    key = next("card:"+str(c["id"]) for c in hand if c["name"] == name)
    t.choose(key)


def main(t, turn):
    seat = t.first if turn % 2 else 3-t.first
    t.forward(lambda: t.view["turn"] == turn and t.view["phase"] == "MAIN1"
              and t.request["kind"] == "InputPassPriority" and t.seat == seat)


def tax(first, name, pay, ai=False):
    # Against Thought Scour, Mystical Dispute needs only one Island.
    blue = name == "Mystical Dispute"
    spell = "Thought Scour" if blue else "Elite Vanguard"
    cost = 1 if name == "Censor" else 3
    turn = 2 if blue or ai else 3 if pay is None or cost == 1 else 4
    if ai:
        turn = 4
    land = "Island" if blue else "Plains"
    with table({land: 36, spell: 24}, first, opponent={"Tundra": 36, name: 24}, ai=ai) as t:
        for i in range(turn):
            main(t, i*2+1)
            cast_from_hand(t, land)
            if i+1 != turn and not ai:
                main(t, i*2+2)
                cast_from_hand(t, "Tundra")
        initial = t.own["libraryCount"]
        cast_from_hand(t, spell)
        if blue:
            t.choose("player:"+str(3-first))
        if not ai:
            t.forward(lambda: t.seat != first)
            cast_from_hand(t, name)
            if name == "Censor":
                assert t.request["kind"] == "dialog" and len(t.request["options"]) == 3
                t.choose("choice:0")
            target, = t.view["stackItems"]
            assert target["source"]["name"] == spell
            key = "stack:"+str(target["id"])
            assert set(t.options) == {key, "cancel"}
            t.choose(key)
            counter, original = t.view["stackItems"]
            assert counter["targets"][0]["stackId"] == original["id"]
            assert sum(c["tapped"] for c in t.opp["battlefield"]) == (1 if blue else 2)
        t.forward(lambda: t.request["kind"] == "InputConfirm" or not t.view["stackItems"])
        if pay is not None:
            assert t.request["kind"] == "InputConfirm" and t.seat == first, (name,t.request)
            assert "支付"+str(cost)+"点法术力" in t.request["message"]
            assert set(t.options) == {"yes", "no"}
            before = t.request["requestId"]
            t.choose("ok", reject=True)
            t.choose("yes" if pay else "no")
            t.choose("yes", reject=True, stale=before)
            t.forward(lambda: not t.view["stackItems"])
        assert name in t.opp["graveyard"]
        assert sum(c["land"] and c["tapped"] for c in t.own["battlefield"]) == 1+(cost if pay else 0)
        if pay:
            assert any(c["name"] == spell for c in t.own["battlefield"])
        elif name == "No More Lies":
            assert [c["name"] for c in t.own["exileCards"]] == [spell]
        else:
            assert spell in t.own["graveyard"]
        assert t.own["libraryCount"] == initial


def mill(first, self_target):
    with table({"Island": 30, "Thought Scour": 30}, first) as t:
        t.use("hand", "Island")
        before = t.own["libraryCount"]
        t.use("hand", "Thought Scour")
        assert set(t.options) == {"player:1", "player:2", "cancel"}
        t.choose("player:"+str(first if self_target else 3-first))
        t.forward(lambda: not t.view["stackItems"])
        assert t.own["handCount"] == 6 and t.own["libraryCount"] == before - (3 if self_target else 1)
        assert len(t.own["graveyard"]) == (3 if self_target else 1)
        assert len(t.opp["graveyard"]) == (0 if self_target else 2)


def fizzle(first):
    with table({"Island": 36, "Repulse": 24}, first,
               opponent={"Tundra": 20, "Savannah Lions": 20, "Unsummon": 20}) as t:
        for turn in range(1, 6):
            main(t, turn)
            cast_from_hand(t, "Island" if turn % 2 else "Tundra")
            if turn == 2:
                cast_from_hand(t, "Savannah Lions")
        target = next("card:"+str(c["id"]) for c in t.opp["battlefield"] if c["creature"])
        before = t.own["libraryCount"]
        cast_from_hand(t, "Repulse")
        t.choose(target)
        t.forward(lambda: t.seat != first)
        cast_from_hand(t, "Unsummon")
        t.choose(target)
        t.forward(lambda: not t.view["stackItems"])
        assert "Repulse" in t.own["graveyard"] and "Unsummon" in t.opp["graveyard"]
        assert t.own["libraryCount"] == before


def counter_tokens(first):
    for counter, spell, subject in [
        ("Swan Song", "Favorable Winds", "结界、瞬间或法术"),
        ("An Offer You Can't Refuse", "Favorable Winds", "非生物"),
        ("Strix Serenade", "Ornithopter", "神器、生物或鹏洛客"),
    ]:
        treasure = counter.startswith("An Offer")
        result = "2个珍宝衍生物。" if treasure else "1个2/2蓝色鸟衍生生物，且具有飞行。"
        message = f"反击目标{subject}咒语。其操控者派出{result}"
        with table({"Island": 30, spell: 30}, first, opponent={"Island": 30, counter: 30}) as t:
            for turn in (1, 2, 3):
                main(t, turn)
                cast_from_hand(t, "Island")
            cast_from_hand(t, spell)
            t.forward(lambda: t.seat != first)
            cast_from_hand(t, counter)
            assert t.request["message"] == message
            original, = t.view["stackItems"]
            key = "stack:" + str(original["id"])
            assert set(t.options) == {key, "cancel"}
            t.choose("cancel")
            cast_from_hand(t, counter)
            t.choose(key)
            response, previous = t.view["stackItems"]
            assert response["targets"][0]["stackId"] == previous["id"] == original["id"]
            assert response["description"] == message
            t.forward(lambda: not t.view["stackItems"])
            for view in t.frame["views"]:
                owner, other = view["players"][::1 if first == 1 else -1]
                assert spell in owner["graveyard"] and counter in other["graveyard"]
                assert not any(c.get("token") for c in other["battlefield"])
                tokens = [c for c in owner["battlefield"] if c.get("token")]
                assert len(tokens) == (2 if treasure else 1)
                for c in tokens:
                    assert c["ownerSeat"] == first and c["tokenSourcePrintingKey"] == response["source"]["printingKey"]
                    assert not c["tapped"]
                    if treasure:
                        assert c["name"] == "Treasure Token" and "法术力" in c["currentRules"]
                    else:
                        assert c["keywords"] == ["FLYING"] and (c["power"], c["toughness"]) == (2, 2)
                        assert c["currentRules"] == "飞行" and c["currentColors"] == 2


if __name__ == "__main__":
    for seat in (1, 2):
        counter_tokens(seat)
        print("PASS counter recipient, token identity and cancellation", seat)
        for pay in (False, True):
            for counter in ("Mana Leak", "No More Lies", "Censor"):
                tax(seat, counter, pay)
            mill(seat, pay)
        tax(seat, "Mystical Dispute", None)
        tax(seat, "Mana Leak", None)
        tax(seat, "Mana Leak", True, ai=True)
        fizzle(seat)
        print("PASS denial costs, exile, reduction, mill, AI, lost target",seat)
