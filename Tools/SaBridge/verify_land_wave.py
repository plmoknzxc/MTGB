"""Additional regression scenarios spanning multiple new land choices."""
from land_smoke import table
from static_smoke import main
from land_wave_checks import key


def opponent_play(t):
    t.forward(lambda: t.seat == 2 and t.view["turn"] == 2 and t.view["phase"] == "MAIN1")
    t.choose(key(t.frame["views"][1]["players"][1]["hand"][0]))


def divided():
    name = "Shatterskull Smashing"
    with table({name:12, "Memnite":4, "Mountain":44}, 1, opponent={"Memnite":60}) as t:
        for i in range(5):
            main(t,1+i*2)
            t.use("hand","Mountain")
            if i == 0:
                t.use("hand","Memnite")
                opponent_play(t)
        before = t.own
        for x in (1,3):
            t.use("hand",name)
            t.choose(f"choice:{x}")
            assert t.request["maxCount"] == min(x,2)
            ids = [v for v in t.options if v.startswith("card:")]
            assert len(ids) == 2
            t.choose(ids[0])
            if x == 1:
                assert ids[1] not in t.options
                t.choose("cancel")
                assert t.own == before
            else:
                t.choose(ids[1])
                t.choose("ok")
                assert t.request["kind"] == "AssignAmount" and t.request["maxCount"] == 3
                t.choose("amount-sub:0")
                assert "confirm-amount" not in t.options
                t.choose("amount-add:1")
                t.choose("confirm-amount")
                main(t,9)
                assert not t.opp["battlefield"] and all(c["land"] for c in t.own["battlefield"])


def mana():
    n = "Arena of Glory"
    with table({n:12,"Memnite":4,"Mountain":44},1) as t:
        t.use("hand","Mountain")
        main(t,3)
        t.use("hand",n)
        before = t.own
        for repeat in range(2):
            t.use("battlefield",n)
            assert "耗竭" in t.options["choice:1"]
            t.choose("choice:1")
            assert t.own["manaPool"] == [0,0,0,2,0,0]
            if not repeat:
                t.choose("undo-mana")
                assert t.own == before
        for turn in (5,7):
            main(t,turn)
            assert next(c["tapped"] for c in t.own["battlefield"] if c["name"]==n) == (turn==5)
    for n,index in (("Exotic Orchard",1),("Reflecting Pool",4),("Meteor Crater",4)):
        with table({n:12,"Llanowar Elves":4,"Forest":44},1,opponent={"Island":60}) as t:
            t.use("hand","Forest")
            t.use("hand","Llanowar Elves")
            opponent_play(t)
            main(t,3)
            t.use("hand",n)
            before = t.own
            t.use("battlefield",n)
            assert t.own["manaPool"] == [int(j==index) for j in range(6)]
            t.choose("undo-mana")
            assert t.own == before


def modes():
    for n in ("Sokenzan, Crucible of Defiance","Boseiju, Who Endures",
              "Otawara, Soaring City","Takenuma, Abandoned Mire"):
        with table({n:12,"Memnite":4,"Mana Confluence":44},1,opponent={"Memnite":60}) as t:
            for i in range(4):
                main(t,1+i*2)
                t.use("hand","Mana Confluence")
                if i==0:
                    opponent_play(t)
            main(t,9)
            before=t.own
            t.use("hand",n)
            assert t.options["choice:0"]=="使用地牌" and "魂力" in t.options["choice:1"]
            t.choose("cancel")
            assert t.own==before
            t.use("hand",n)
            t.choose("choice:0")
            assert t.own["battlefield"][-1]["name"]==n and not t.view["stackCount"]


def channel_ai():
    for n in ("Boseiju, Who Endures", "Eiganjo, Seat of the Empire", "Otawara, Soaring City",
              "Sokenzan, Crucible of Defiance", "Takenuma, Abandoned Mire"):
        combat = n.startswith("Eiganjo")
        recover = n.startswith("Takenuma")
        deck = {"Memnite":12,"Shock":20,"Mountain":28} if combat or recover else {"Memnite":60}
        with table(deck, 1, opponent={n:16,"Memnite":11,"Mana Confluence":33},ai=True,life=50) as t:
            if not combat and not recover:
                t.use("hand","Memnite")
            for _ in range(220):
                items = [i for i in t.view["stackItems"] if i["source"]["name"] == n]
                if items:
                    assert items[0]["kind"] == "ability" and "魂力" in items[0]["description"]
                    break
                assert t.view["turn"] <= 15, n
                choice = "ok"
                if combat and t.request["kind"] == "InputAttack" and t.view["turn"] > 6:
                    if not any(c["attacking"] for c in t.own["battlefield"]):
                        choice = next((x for x in t.options if x.startswith("attack:")), "ok")
                if ((combat or recover) and t.request["kind"] == "InputPassPriority"
                        and t.view["phase"] == "MAIN1" and t.view["turnSeat"] == 1 and not t.view["stackCount"]):
                    # Put a creature in the AI graveyard so Takenuma has a useful return.
                    kill = recover and any(v["name"] == "Memnite" for v in t.opp["battlefield"])
                    choice = next((key(c) for c in t.own["hand"] if key(c) in t.options
                                   and (c["name"] != "Shock" or kill)), "ok")
                if t.request["kind"] == "InputSelectTargets":
                    choice = next(key(v) for v in t.opp["battlefield"]
                                  if v["name"] == "Memnite" and key(v) in t.options)
                t.choose(choice if choice in t.options else next(iter(t.options)))
            else:
                raise AssertionError(n)


if __name__ == "__main__":
    channel_ai()
    divided()
    mana()
    modes()
    print("PASS five AI Channel activations, variable target caps, allocation, undo, exert, mana sources and Channel land drops")
