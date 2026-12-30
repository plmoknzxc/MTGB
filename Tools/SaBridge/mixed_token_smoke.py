"""Exercise six simultaneous death triggers across two token generators."""
from audit_token_events import leaks
from delve_smoke import submit
from frontier_checks import until
from land_smoke import KEYS, table
from pipeline_smoke import pay
from static_smoke import main


def check():
    first, second = "Dance with Devils", "Devils' Playground"
    pool = {first: 8, second: 8, "Wrath of God": 8, "Mana Confluence": 36}
    with table(pool, 1, life=100, opponent={"Island": 60}) as t:
        for turn in range(1, 12, 2):
            main(t, turn)
            t.use("hand", "Mana Confluence")
            if turn in (7, 11):
                pay(t, "GGGR" if turn == 7 else "GGGGRR")
                t.use("hand", first if turn == 7 else second)
                main(t, turn)
        sources = {c["id"]: c["tokenSourcePrintingKey"] for c in t.own["battlefield"] if c.get("token")}
        assert len(sources) == 6
        assert list(sources.values()).count(KEYS[first]) == 2
        assert list(sources.values()).count(KEYS[second]) == 4
        main(t, 13)
        pay(t, "WWGG")
        life = [p["life"] for p in t.view["players"]]
        t.use("hand", "Wrath of God")
        until(t, lambda: t.request["kind"] == "OrderAbilities")
        assert not leaks(t.frame, first)
        order = [5, 2, 1, 6, 3, 4]
        submit(t, order)
        seen = set()
        for i in range(6):
            assert t.request["kind"] == "InputSelectTargets" and not leaks(t.frame, first)
            src = t.request["sourceCard"]
            assert src["tokenSourcePrintingKey"] == sources[src["id"]] and src["id"] not in seen
            seen.add(src["id"])
            t.choose("player:" + str(1 + i % 2))
        for view in t.frame["views"]:
            items = view["stackItems"]
            assert len(items) == 6
            assert {it["source"]["id"]: it["source"]["tokenSourcePrintingKey"] for it in items} == sources
        assert not leaks(t.frame, first)
        for count in range(5, -1, -1):
            until(t, lambda: t.view["stackCount"] == count)
            life[count % 2] -= 1
            assert life == [p["life"] for p in t.view["players"]]


if __name__ == "__main__":
    check()
    print("PASS mixed tokens, two printings, six targets and alternating damage")

