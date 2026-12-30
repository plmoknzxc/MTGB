"""Exercise partial and cancelled menace groups, including damage allocation."""
from evasion_smoke import main, permanent, play_other, second, table


def attack(first, defenders):
    name = "Goblin Trailblazer"
    with table({"Mountain": 30, name: 30}, first,
               opponent={"Island": 30, "Steel Wall": 30}) as t:
        t.use("hand", "Mountain")
        second(t)
        play_other(t, "Island")
        play_other(t, "Steel Wall")
        main(t, 3)
        t.use("hand", "Mountain")
        t.use("hand", name)
        t.forward(lambda: t.seat != first and t.view["turn"] == 4 and t.view["phase"] == "MAIN1")
        if defenders == 2:
            play_other(t, "Steel Wall")
        main(t, 5)
        attacker = permanent(t.own, name)
        assert attacker["keywords"] == ["MENACE"]
        walls = [c["id"] for c in t.opp["battlefield"] if c["name"] == "Steel Wall"]
        assert len(walls) == defenders
        t.forward(lambda: t.request["kind"] == "InputAttack")
        t.choose("attack-all")
        t.choose("ok")
        t.forward(lambda: t.request["kind"] == "InputBlock" or t.view["phase"] == "MAIN2")
        options = [f"block:{b}:{attacker['id']}" for b in walls]
        if defenders == 1:
            assert options[0] not in t.options
            t.choose(options[0], reject=True)
        else:
            assert "ok" in t.options
            t.choose(options[0])
            assert "ok" not in t.options
            t.choose("ok", reject=True)
            t.choose(f"block-remove:{walls[0]}")
            assert "ok" in t.options
            t.choose(options[1])
            t.choose(options[0])
            assert "ok" in t.options
            t.choose(f"block-remove:{walls[1]}")
            assert "ok" not in t.options
            t.choose(options[1])
            t.choose("ok")
            t.forward(lambda: t.request["kind"] == "AssignAmount" or t.view["phase"] == "MAIN2")
            assert t.request["kind"] == "AssignAmount"
            assert t.request["sourceCard"]["id"] == attacker["id"]
            rows = t.request["allocations"]
            assert sorted(x["targetId"] for x in rows) == sorted(walls)
            assert sum(x["amount"] for x in rows) == 2
            t.choose("amount-sub:" + str(next(x["id"] for x in rows if x["amount"])))
            t.choose("confirm-amount", reject=True)
            t.choose("reset-amount")
            t.choose("confirm-amount")
        t.forward(lambda: t.view["phase"] == "MAIN2")
        assert t.opp["life"] == (18 if defenders == 1 else 20)


if __name__ == "__main__":
    for seat in (1, 2):
        for n in (1, 2):
            attack(seat, n)
    print("PASS menace, group cancellation, lone blocker rejection and combat damage from both seats")
