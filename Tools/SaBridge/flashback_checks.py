"""Cast the same physical card twice and inspect both public views."""
from land_smoke import KEYS, table
from static_smoke import main
from token_events import CASES


def check(name, spec, colors):
    from pipeline_smoke import pay
    parts = spec["cost"].split()
    second = [m for m in parts if not m.isdigit()] + ["G"] * sum(int(m) for m in parts if m.isdigit())
    count = spec["ops"][0][1]
    printing = KEYS[name]
    with table({name: 8, "Mana Confluence": 52}, 1, life=100) as t:
        for i in range(max(len(colors), len(second))):
            turn = 1 + 2*i
            main(t, turn)
            t.use("hand", "Mana Confluence")
        for repeat, (zone, cost, origin) in enumerate((
            ("hand", colors, "Hand"), ("graveyardCards", second, "Graveyard")
        )):
            if repeat:
                turn += 2
                main(t, turn)
            pay(t, cost)
            t.use(zone, name)
            for v in t.frame["views"]:
                spell, = v["stackItems"]
                assert spell["kind"] == "spell" and spell["castFrom"] == origin
                assert spell["description"] == spec["trigger"]
                assert spell["source"]["printingKey"] == printing
            main(t, turn)
            for v in t.frame["views"]:
                player = v["players"][0]
                tokens = [c for c in player["battlefield"] if c.get("token")]
                assert len(tokens) == (repeat+1)*count
                assert all(c["tokenSourcePrintingKey"] == printing for c in tokens)
                assert sum(c["tapped"] for c in tokens) == count * spec["ops"][0][2]
                assert sum(c["name"] == name for c in player["graveyardCards"]) == 1-repeat
                assert sum(c["name"] == name for c in player["exileCards"]) == repeat
        if CASES[name]["key"] == "g_2_2_bird_landfall_pump":
            t.use("hand", "Mana Confluence")
            assert t.request["kind"] == "OrderAbilities"
            from delve_smoke import submit
            submit(t, [2, 1])
            assert t.view["stackCount"] == 2
            main(t, turn)
            assert [c["power"] for c in t.own["battlefield"] if c.get("token")] == [3, 3]
            main(t, turn+2)
            assert [c["power"] for c in t.own["battlefield"] if c.get("token")] == [2, 2]
