"""Exercise both AI seats in the granted-provoke interaction (seed 819)."""
from land_smoke import table
from static_smoke import main, permanent


def defending_ai():
    with table({"Hunter Sliver":12,"Metallic Sliver":4,"Mountain":44},1,opponent={"Memnite":60},ai=True) as t:
        t.use("hand","Mountain")
        t.use("hand","Metallic Sliver")
        main(t,3)
        t.use("hand","Mountain")
        t.use("hand","Hunter Sliver")
        main(t,3)
        c=permanent(t.own,"Metallic Sliver")
        t.forward(lambda:t.request["kind"]=="InputAttack" and t.seat==1)
        t.choose("attack:"+str(c["id"])+":player:2")
        t.choose("ok")
        assert t.request["kind"] == "InputSelectTargets" and len(t.opp["battlefield"]) >= 2
        target=t.opp["battlefield"][-1]["id"]
        t.choose(f"card:{target}")
        t.forward(lambda:'yes' in t.options)
        t.choose("yes")
        t.forward(lambda:t.view["phase"] in ("COMBAT_DECLARE_BLOCKERS","MAIN2"))
        defender = next(card for card in t.opp["battlefield"] if card["id"] == target)
        assert defender["blocking"] and defender["blockedAttackerIds"] == [c["id"]]


def attacking_ai():
    with table({"Memnite":60}, 1, opponent={"Hunter Sliver":12,"Metallic Sliver":4,"Mountain":44}, ai=True) as t:
        for _ in range(2):
            t.use("hand","Memnite")
            main(t,1)
        t.forward(lambda: t.request["kind"] == "InputBlock" and "ok" not in t.options)
        assert t.seat == 1 and len(t.options) == 2
        for option in list(t.options):
            t.choose(option)
            if "ok" in t.options:
                break
        t.choose("ok")
        turn = t.view["turn"]
        t.forward(lambda: t.view["turn"] > turn)
        assert t.own["life"] == 20


if __name__ == "__main__":
    defending_ai()
    attacking_ai()
    print("PASS granted provoke, AI attacking and defending")
