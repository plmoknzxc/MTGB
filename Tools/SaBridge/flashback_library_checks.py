"""Flashback library decisions through the same private pickers and public reveals."""
from arrange_smoke import private
from frontier_checks import key
from land_smoke import KEYS, table
from static_smoke import main


def check(name, spec, colors, second):
    from pipeline_smoke import pay
    op = spec["target"].removeprefix("library_")
    search = op in ("teachings","ambition","path","recon")
    land = "Mana Confluence"
    helper = "Forest" if op in ("path","recon") else "Shock" if op in ("arcane","teachings") else "Memnite"
    with table({name:12, helper:19, land:29}, 1, life=100) as t:
        turn = 1
        for _ in range(30):
            main(t, turn)
            if any(c["name"] == land for c in t.own["hand"]):
                t.use("hand",land)
            if len(t.own["battlefield"]) >= max(len(colors),len(second)):
                break
            turn += 2
        else:
            raise AssertionError(name)
        for grave,mana in enumerate((colors,second)):
            if grave:
                turn += 2
                main(t,turn)
            pay(t,mana)
            source = next(c for c in t.own["graveyardCards" if grave else "hand"] if c["name"] == name)
            t.choose(key(source))
            for view in t.frame["views"]:
                spell, = view["stackItems"]
                assert spell["description"] == spec["trigger"] and spell["source"]["printingKey"] == KEYS[name]
                assert spell["castFrom"] == ("Graveyard" if grave else "Hand")
            before = t.own
            t.forward(lambda: t.request["kind"] != "InputPassPriority" or not t.view["stackCount"])
            private(t)
            if op in ("scour","gaze","laguna"):
                arrange(t,op,grave,before)
            else:
                pick(t,op,spec,grave,before,search)
            main(t,turn)
            private(t)
            for view in t.frame["views"]:
                own = view["players"][0]
                assert sum(c["name"] == name for c in own["exileCards"]) == grave


def arrange(t,op,grave,before):
    n = {"scour":2, "gaze":3, "laguna":1}[op]
    assert t.request["kind"] == ("Scry" if op == "scour" else "Surveil")
    assert t.request["maxCount"] == n and t.seat == 1
    picks = t.request["options"][::2]
    assert len(picks) == n
    for i,o in enumerate(picks):
        assert o["card"]["ownerSeat"] == 1 and o["card"]["zone"] == "Library"
        choice = "bottom" if i == grave else "top"
        t.choose("scry-" + choice + ":" + str(o["card"]["id"]))
        private(t)
    if n > 1:
        assert "confirm-scry" in t.options
        t.choose("confirm-scry")
    draw = int(op != "gaze")
    drop = int(op != "scour" and grave < n)
    assert t.own["handCount"] == before["handCount"] + draw
    assert t.own["libraryCount"] == before["libraryCount"] - draw - drop
    if drop:
        assert any(c["printingKey"] == picks[grave]["card"]["printingKey"] for c in t.own["graveyardCards"])


def pick(t,op,spec,grave,before,search):
    public = []
    if op == "tracker":
        assert t.seat == 2 and t.request["kind"] == "RevealCards"
        public = [key(c) for c in t.request["previewCards"]]
        assert len(public) == 4
        t.choose("confirm-cards")
    req = t.request
    assert t.seat == 1 and req["kind"] == "InputSelectCardsFromList"
    assert req["message"] == spec["trigger"] and req["sourceCardId"]
    available = {o["id"]:o["card"] for o in req["options"] if o.get("card")}
    assert all(c["zone"] == "Library" and c["ownerSeat"] == 1 for c in available.values())
    if search:
        assert req["selectionPurpose"] == "librarySearch" and not req.get("previewCards")
        if op == "ambition":
            assert len(available) == before["libraryCount"]
        else:
            assert all(c["name"] in (("Shock","Mystical Teachings") if op == "teachings" else ("Forest",))
                       for c in available.values())
    else:
        shown = req["previewCards"]
        assert len(shown) == {"festival":5, "revelation":3, "window":3, "deluge":7 if grave else 4}.get(op,4)
        if public:
            assert public == list(map(key,shown))
        for card in shown:
            allowed = (card["name"] == "Memnite" if op in ("window","tracker")
                       else not card["land"] if op == "arcane"
                       else card["name"] != "Storm the Festival" if op == "festival" else True)
            assert (key(card) in available) == allowed
            if not allowed:
                t.choose(key(card),reject=True)
    limit = 2 if op in ("festival","deluge") or op == "ambition" and grave else 1
    required = op in ("ambition","revelation","alchemy","tracker","deluge")
    assert (req["minCount"],req["maxCount"]) == (limit if required else 0, limit)
    if required:
        t.choose("ok",reject=True)
    chosen = list(available)[-limit:]
    t.choose(chosen[0])
    t.choose(chosen[0])
    assert req["options"] == t.request["options"]
    for option in chosen:
        t.choose(option)
    t.choose("ok",reject=True,stale=req["requestId"])
    t.choose("ok")
    if op in ("window","arcane","teachings"):
        assert t.seat == 2 and t.request["kind"] == "RevealCards"
        selected, = t.request["previewCards"]
        assert selected["zone"] == "Hand" and selected["printingKey"] == available[chosen[0]]["printingKey"]
        t.choose("confirm-cards")
    assert t.request["kind"] == "InputPassPriority"
    battlefield = op in ("festival","path","recon")
    target = "battlefield" if battlefield else "hand"
    old = set(map(key,before[target]))
    result = [c for c in t.own[target] if key(c) not in old]
    assert sorted(c["printingKey"] for c in result) == sorted(available[k]["printingKey"] for k in chosen)
    if op in ("path","recon"):
        assert all(c["tapped"] for c in result)
    mill = op in ("revelation","alchemy","window","tracker")
    assert t.own["libraryCount"] == before["libraryCount"] - (len(shown) if mill else limit)
    assert not t.own["libraryCards"]


def check_decline(name, colors, empty):
    """Reverse the acting seat. A look with no eligible card still shows the whole group."""
    from pipeline_smoke import pay
    land = "Mana Confluence"
    tracker = name == "Tracker's Instincts"
    window = name == "Tapping at the Window"
    n = 3 if window else 4
    helper = "Shock" if name == "Arcane Infusion" else "Memnite"
    pool = {name:18, land:42} if empty else {name:12, helper:19, land:29}
    with table(pool, 2, life=100) as t:
        for turn in range(1,31,2):
            main(t,turn)
            if any(c["name"] == land for c in t.own["hand"]):
                t.use("hand",land)
            if len(t.own["battlefield"]) >= len(colors) and any(c["name"] == name for c in t.own["hand"]):
                break
        else:
            raise AssertionError(name)
        pay(t,colors)
        t.use("hand",name)
        prior = t.own
        t.forward(lambda: t.request["kind"] != "InputPassPriority" or not t.view["stackCount"])
        if tracker:
            assert t.seat == 1 and t.request["kind"] == "RevealCards"
            assert len(t.request["previewCards"]) == n
            t.choose("confirm-cards")
        private(t)
        assert t.seat == 2 and t.request["kind"] == "InputSelectCardsFromList"
        assert t.request["minCount"] == 0
        assert t.request["maxCount"] == (0 if empty else 1)
        shown = t.request["previewCards"]
        assert len(shown) == n and all(c["ownerSeat"] == 2 for c in shown)
        if empty:
            assert set(t.options) == {"ok"}
            t.choose(key(shown[0]),reject=True)
        t.choose("ok")
        assert t.request["kind"] == "InputPassPriority"
        private(t)
        assert t.own["handCount"] == prior["handCount"]
        assert t.own["libraryCount"] == prior["libraryCount"] - (n if tracker or window else 0)
        assert not t.own["libraryCards"]


if __name__ == "__main__":
    check_decline("Tracker's Instincts", "GG", True)
    check_decline("Tapping at the Window", "GG", True)
    check_decline("Tapping at the Window", "GG", False)
    check_decline("Arcane Infusion", "UR", False)
    print("PASS private and public library decisions with seat 2")
