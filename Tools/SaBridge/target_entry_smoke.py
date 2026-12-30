"""Two-seat tests for targeted ETB triggers and MTGB's existing targeting UI."""
from catalog import safe_family
from land_smoke import table


def check_filters():
    script = ("Name:Test\nManaCost:U\nTypes:Creature Bird\nPT:1/1\nK:Flying\n"
              "T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | "
              "Execute$ TrigTap | TriggerDescription$ When this creature enters, tap target permanent.\n"
              "SVar:TrigTap:DB$ Tap | ValidTgts$ Permanent | TgtPrompt$ Select target permanent\n"
              "Oracle:Flying\\nWhen this creature enters, tap target permanent.")
    assert safe_family(script)
    for old, new in [("Permanent", "Creature"), ("DB$ Tap", "DB$ Untap"),
                     ("TgtPrompt", "TargetMin$ 0 | TgtPrompt"), ("TgtPrompt", "Optional$ True | TgtPrompt"),
                     ("Execute$", "OptionalDecider$ You | Execute$"), ("Card.Self", "Creature"),
                     ("TgtPrompt", "SubAbility$ More | TgtPrompt")]:
        assert not safe_family(script.replace(old, new)), new


def main_phase(t, turn):
    t.forward(lambda: t.seat == (t.first if turn % 2 else 3-t.first)
              and t.view["turn"] == turn and t.view["phase"] == "MAIN1")


def cast(t, land, name, cost):
    for i in range(cost):
        if i:
            main_phase(t, 2*i+1)
        t.use("hand", land)
    card = t.use("hand", name)
    assert t.view["stackItems"][0]["kind"] == "spell"
    t.forward(lambda: t.request.get("kind") == "InputSelectTargets" or
              not t.view["stackCount"] or t.view["stackItems"][0]["kind"] == "trigger")
    return card


def check_choice(t, text):
    r = t.request
    assert t.seat == t.first and r["kind"] == "InputSelectTargets"
    assert r["minCount"] == r["maxCount"] == r["remainingCount"] == 1
    assert r["abilityKind"] == "trigger" and r["message"] == r["abilityText"] == text
    assert r["sourceCard"] in t.own["battlefield"] and r["sourceCardId"] == r["sourceCard"]["id"]
    assert not t.view["stackCount"] and not {"ok","cancel"} & t.options.keys()
    t.choose("cancel", reject=True)
    t.choose("card:999999", reject=True)
    t.choose(next(iter(t.options)), reject=True, stale=r["requestId"]-1)


def trigger(t, text):
    item, = t.view["stackItems"]
    assert item["kind"] == "trigger" and item["description"] == text and item["controllerSeat"] == t.first
    assert all(view["stackItems"] == [item] for view in t.frame["views"])
    target, = item["targets"]
    return target


def player(first):
    with table({"Mountain": 33, "Sparkmage Apprentice": 27}, first) as t:
        cast(t, "Mountain", "Sparkmage Apprentice", 2)
        text = "此生物对任意一个目标造成1点伤害。"
        check_choice(t, text)
        assert set(t.options) == {"player:1", "player:2", "card:"+str(t.request["sourceCardId"])}
        t.choose("player:"+str(3-first))
        assert trigger(t, text)["playerSeat"] == 3-first
        t.forward(lambda: not t.view["stackCount"])
        assert t.opp["life"] == 19 and t.own["life"] == 20


def discard(first):
    with table({"Swamp": 33, "Ravenous Rats": 27}, first) as t:
        cast(t, "Swamp", "Ravenous Rats", 2)
        # Only one opponent. SA has chosen it automatically, the UI still needs an arrow.
        assert trigger(t, "目标对手弃1张牌。")["playerSeat"] == 3-first
        t.forward(lambda: t.request["kind"] == "InputSelectCardsFromList")
        assert t.seat == 3-first
        hand = t.frame["views"][2-first]["players"][2-first]["hand"]
        assert all(o["card"] in hand for o in t.request["options"])
        t.choose("card:"+str(t.own["hand"][0]["id"]), reject=True)
        chosen = hand[0]
        t.choose("card:"+str(chosen["id"]))
        t.choose("ok")
        assert t.opp["handCount"] == len(hand)-1 and t.opp["graveyardCards"][-1]["printingKey"] == chosen["printingKey"]


def automatic(first):
    for creature,land,mana in (("Exclusion Mage","Island",3),("Monk Realist","Plains",2),("Man-o'-War","Island",3)):
        with table({land:33, creature:27},first) as t:
            card = cast(t,land,creature,mana)
            if creature == "Man-o'-War":
                item, = t.view["stackItems"]
                target = trigger(t, "将目标生物移回其拥有者手上。")
                assert target["card"] == item["source"]
                prior = t.own["handCount"]
                t.forward(lambda: not t.view["stackCount"])
                assert t.own["handCount"] == prior+1
                assert any(c["printingKey"] == card["printingKey"] for c in t.own["hand"])
            else:
                assert not t.view["stackCount"] and t.request["kind"] == "InputPassPriority"


def fizzled(first):
    with table({"Island":33,"Network Disruptor":27}, first, opponent={"Island":33,"Unsummon":27}) as t:
        t.use("hand", "Island")
        main_phase(t, 2)
        def remote(name):
            hand=t.frame["views"][2-first]["players"][2-first]["hand"]
            t.choose("card:"+str(next(c for c in hand if c["name"]==name)["id"]))
        remote("Island")
        main_phase(t, 3)
        cast(t, "Island", "Network Disruptor", 1)
        text = "横置目标永久物。"
        check_choice(t, text)
        assert len(t.options) == 4
        for o in t.request["options"]:
            assert o["card"] in t.own["battlefield"]+t.opp["battlefield"]
        source = t.request["sourceCard"]
        key = "card:"+str(source["id"])
        t.choose(key)
        assert trigger(t, text)["card"] == source
        t.forward(lambda: t.seat != first)
        remote("Unsummon")
        t.choose(key)
        t.forward(lambda: t.view["stackCount"] == 1)
        target = trigger(t, text)
        assert target["leftZone"] and target["id"] == source["id"] and "card" not in target
        t.forward(lambda: not t.view["stackCount"])
        assert not any(c["creature"] for c in t.own["battlefield"])
        assert sum(c["tapped"] for c in t.own["battlefield"]) == 1


def ai_target(first):
    with table({"Island":60}, first, opponent={"Island":33, "Network Disruptor":27}, ai=True) as t:
        t.use("hand", "Island")
        t.forward(lambda: t.view["stackItems"] and t.view["stackItems"][0]["kind"] == "trigger")
        item, = t.view["stackItems"]
        assert item["controllerSeat"] == 3-first
        assert item["targets"][0]["id"] == t.own["battlefield"][0]["id"]
        t.forward(lambda: not t.view["stackCount"])
        assert t.own["battlefield"][0]["tapped"]


if __name__ == "__main__":
    check_filters()
    for seat in (1,2):
        for case in (player,discard,automatic,fizzled,ai_target):
            case(seat)
            print("PASS targeted ETB",case.__name__,seat)
