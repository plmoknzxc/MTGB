"""Exercise the actual library picker, hidden information and multi-card reveal."""
from land_smoke import table, KEYS
from static_smoke import main
from frontier_checks import key


def unchanged(t, before):
    assert t.request["kind"] == "InputPassPriority"
    for field in ("libraryCount", "hand", "battlefield"):
        assert before[field] == t.own[field], field


SAMPLES = {
    "merc": "Rampart Crawler", "rebel": "Fresh Volunteers", "equipment": "Bone Saw",
    "legend": "Isamaru, Hound of Konda", "walker": "Garruk, Caller of Beasts",
    "one": "Shock", "cheap": "Shock", "blue": "Counterspell", "permanent": "Memnite",
    "swamp": "Swamp", "plains": "Plains", "small": "Memnite", "myr": "Memnite",
    "enchant": "Arcane Flight", "aura": "Arcane Flight", "green": "Runeclaw Bear",
    "worker": "Foundry Assembler", "merfolk": "Merfolk of the Pearl Trident",
    "elf": "Llanowar Elves", "goblin": "Goblin Piker", "dragon": "Shivan Dragon",
    "any": "Memnite",
}


def check(name, spec, colors, first=1, path="normal"):
    from pipeline_smoke import pay
    mode, limit, may = spec["ops"][0]
    dest, tapped, _ = spec["ops"][1]
    family = spec["target"].rstrip("0123456789")
    helper = name if family == "named" else SAMPLES.get(family, "Forest")
    land = "Mana Confluence"
    pool = {name: 12, land: 34}
    pool[helper] = pool.get(helper, 0) + 14
    cost = []
    for x in spec["cost"].split():
        if x not in ("T", "Sac<1/CARDNAME>"):
            cost.extend("G"*int(x) if x.isdigit() else x)
    with table(pool, first, life=120) as t:
        for turn in range(1, 47, 2):
            main(t, turn)
            if any(c["name"] == land for c in t.own["hand"]):
                t.use("hand", land)
            if len(t.own["battlefield"]) >= max(len(colors), len(cost)) and any(c["name"] == name for c in t.own["hand"]):
                break
        else:
            raise AssertionError(name)
        pay(t, colors)
        t.use("hand", name)
        if mode == "activate":
            turn += 2
            main(t, turn)
            pay(t, cost)
            t.use("battlefield", name)
        if mode == "entry":
            t.forward(lambda: any(i["kind"] == "trigger" for i in t.view["stackItems"]))
        for view in t.frame["views"]:
            item, = view["stackItems"]
            assert item["kind"] == {"entry":"trigger","activate":"ability","spell":"spell"}[mode]
            assert item["source"]["printingKey"] == KEYS[name]
            if mode != "spell":
                assert item["description"] == spec["trigger"], (name, item["description"])
        t.forward(lambda: t.request["kind"] != "InputPassPriority" or not t.view["stackCount"])
        if may:
            assert t.request["kind"] == "InputConfirm", (name, t.request["kind"])
            if path == "decline":
                before = t.own
                t.choose("no")
                unchanged(t, before)
                return
            t.choose("yes")
        req = t.request
        assert t.seat == first and req["kind"] == "InputSelectCardsFromList", (name,req["kind"])
        assert req["message"] == spec["trigger"], (name,req["message"])
        assert req["selectionPurpose"] == "librarySearch" and not req.get("previewCards")
        opts = {o["id"]:o["card"] for o in req["options"] if o.get("card")}
        assert all(c["zone"]=="Library" and c["ownerSeat"]==first for c in opts.values())
        matches = [k for k,c in opts.items() if c["name"] == helper]
        assert matches and req["maxCount"] == min(limit,len(opts)), (name,len(opts),req["maxCount"])
        assert req["minCount"] == int(family == "any")
        if family == "any":
            assert len(opts) == t.own["libraryCount"]
            t.choose("ok", reject=True)
        elif family not in ("permanent","land"):
            assert not any(c["name"] == land for c in opts.values())
        if path == "empty":
            before = t.own
            t.choose("ok")
            unchanged(t, before)
            return
        chosen = matches[-limit:]
        t.choose(chosen[0])
        t.choose(chosen[0])
        assert t.request["options"] == req["options"]
        before = t.own
        for option in chosen:
            t.choose(option)
        t.choose("ok", reject=True, stale=req["requestId"])
        t.choose("ok")
        if dest=="Hand" and family!="any":
            assert t.seat == 3-first and t.request["kind"] == "RevealCards"
            visible = t.request["previewCards"]
            assert len(visible)==len(chosen)
            assert all(c["zone"]=="Hand" and c["printingKey"]==KEYS[helper] for c in visible)
            t.choose("confirm-cards")
        assert t.request["kind"] == "InputPassPriority"
        main(t,turn)
        zone = dest.lower()
        old = set(map(key,before[zone]))
        new = [c for c in t.own[zone] if key(c) not in old]
        assert len(new) == len(chosen) and all(c["name"] == helper for c in new)
        assert t.own["libraryCount"] == before["libraryCount"] - len(chosen)
        if dest=="Battlefield":
            assert all(c["tapped"] == bool(tapped) for c in new)


if __name__ == "__main__":
    import json
    import os
    from pathlib import Path
    from collections import Counter
    from search_wave import CASES

    approvals = Path(os.environ.get("MTGB_SA_TRIAL", Path(__file__).with_name("approved_keywords.json")))
    checks = json.loads(approvals.read_bytes())["checks"]
    tested = Counter()
    for name, row in CASES.items():
        spec = checks[name]
        symbols = spec["lines"][0].split(":")[1].split()
        colors = [sym[0] for sym in symbols if not sym.isdigit()]
        colors += ["G"] * sum(int(sym) for sym in symbols if sym.isdigit())
        paths = ["normal"]
        if row["optional"] == "1":
            paths.append("decline")
        if row["filter"] != "any":
            paths.append("empty")
        for path in paths:
            check(name, spec, colors, first=2, path=path)
            tested[path] += 1
    print("PASS library searches, second seat", dict(tested))
