"""Four-seat Magic Presents regression on the installed Forge bridge. Uses only temporary files."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile

combat = runpy.run_path(str(Path(__file__).with_name("Test-FourCombatRestrictions.py")))
runtime = combat["RT"]


def capture_event(name, view):
    folder = os.environ.get("MTGB_EVENT_CAPTURE")
    if folder:
        (Path(folder) / (name + ".json")).write_text(json.dumps(view, ensure_ascii=False), encoding="utf8")


def loki(match, block):
    match.until(lambda: match.request["kind"] == "ChooseOptions")
    assert match.request["seat"] == match.view["lokiSeat"] == 1
    assert [p["life"] for p in match.view["players"]] == [60] * 4
    choices = match.request["options"]
    assert len([o for o in choices if o["id"].startswith("select:")]) == 10
    match.pick(next(o["id"] for o in choices if "壮丽幻象" in o["label"]))
    match.pick(next(k for k in match.ids if k == "ok" or "confirm" in k))
    match.until(lambda: match.request["kind"] == "InputAttack")
    creatures = match.view["players"][0]["battlefield"]
    assert sum(c["name"].startswith("Illusion") and str(c["power"]) == str(c["toughness"]) == "3" for c in creatures) == 3
    bear = match.card(1, "Grizzly Bears")
    match.pick(match.attack(bear, 2))
    match.pick("ok")
    if block:
        match.until(lambda: match.request["kind"] == "InputBlock" and match.request["seat"] == 3)
        match.pick(f"block:{match.card(3, 'Grizzly Bears')}:{bear}")
        match.pick("ok")
    match.until(lambda: match.request["kind"] == "ChooseOptions")
    assert match.view["turn"] == 3
    assert [p["life"] for p in match.view["players"][1:]] == ([60] if block else [58]) * 3
    assert not any("壮丽幻象" in o["label"] for o in match.request["options"])


def first_turn_draws(match, loki_seat):
    def hands():
        return [[c["name"] for c in view["players"][i]["hand"]] for i, view in enumerate(match.views)]

    match.until(lambda: match.request["kind"] == "ChooseOptions")
    opening = hands()
    assert opening == [["Slaughter Pact"] if i == loki_seat else [] for i in range(1, 5)], opening
    # Subversion affects each opponent individually, then gives Loki the combined life loss.
    life = [p["life"] for p in match.view["players"]]
    assert life == [63 if i == loki_seat else 57 for i in range(1, 5)], life
    match.pick(next(o["id"] for o in match.request["options"] if "壮丽幻象" in o["label"]))
    match.pick("confirm-cards")
    match.until(lambda: match.view["turn"] == 2 and match.view["phase"] == "MAIN1"
                and match.request["kind"] == "InputPassPriority")
    assert hands() == [["Slaughter Pact"]] * 4, hands()
    first = match.request["seat"]
    match.pick("ok")
    caster = match.request["seat"]
    assert caster not in (first, loki_seat)
    spell = match.views[caster-1]["players"][caster-1]["hand"][0]
    victim = match.card(loki_seat, "Grizzly Bears")
    match.pick(f"card:{spell['id']}")
    assert match.request["seat"] == caster and f"card:{victim}" in match.ids, (match.request["kind"], match.ids)
    match.pick(f"card:{victim}")
    match.until(lambda: "Grizzly Bears" in match.view["players"][loki_seat-1]["graveyard"])


def trick_board(match, loki_seat):
    def board(view):
        return next(m["lokiTricks"] for m in view["players"][loki_seat-1]["effectMarkers"] if m["name"] == "洛基的诡计")

    def check(marked, capture):
        expected = board(match.view)
        assert len({t["name"] for t in expected}) == len(expected) == 10
        assert all(t["rules"].strip() and type(t["marked"]) is bool for t in expected)
        assert {t["name"] for t in expected if t["marked"]} == marked
        assert all(board(v) == expected for v in match.views)
        capture_event(capture,match.views[0])

    def choose(name):
        match.pick(next(o["id"] for o in match.request["options"] if name in o["label"]))
        match.pick("confirm-cards")
        match.until(lambda: bool(match.view["stackItems"]))

    match.until(lambda: match.request["kind"] == "ChooseOptions")
    check(set(),"Loki-board-initial")
    choose("壮丽幻象")
    check({"壮丽幻象"},"Loki-board-marked")
    match.until(lambda: match.request["kind"] == "ChooseOptions")
    assert not any("壮丽幻象" in o["label"] for o in match.request["options"])
    choose("时间戏法")
    check({"壮丽幻象","时间戏法"},"Loki-board-reset-pending")
    match.until(lambda: not match.view["stackItems"])
    check(set(),"Loki-board-cleared")
    match.until(lambda: match.request["kind"] == "ChooseOptions")
    assert len([o for o in match.request["options"] if o["id"].startswith("select:")]) == 10


TRICK_CASES = {
    "clone": "无序之主",
    "destroy": "择乱而行",
    "destroy none": "择乱而行",
    "discount": "秘法欺瞒",
    "sweep": "祸乱降临",
    "steal": "混乱使者",
    "destroy after transfer": "择乱而行",
    "steal after transfer": "混乱使者",
    "reveal": "幻境揭幕",
    "discard instant": "谋士洞见",
    "discard two": "谋士洞见",
    "stun": "随兴织法",
}


def trick_position(case):
    seats = [
        {"Battlefield": ["Grizzly Bears", "Llanowar Elves", "Sol Ring", "Darksteel Ingot"]} for _ in range(4)
    ]
    seats[0]["Battlefield"].append("Isamaru, Hound of Konda")
    seats[0]["Library"] = ["Mountain", "Island", "Lightning Bolt", "Forest", "Swamp", "Plains"]
    if case == "discount":
        seats[0]["Hand"] = ["Pithing Needle", "Soul-Guide Lantern"]
    if case in ("steal", "stun"):
        seats[1]["Tapped"] = ["Grizzly Bears"]
    if case.endswith("after transfer"):
        seats[1]["Battlefield"].append("Merieke Ri Berit")
        for p in seats[2:]:
            p["Battlefield"].append("Ornithopter")
    return seats


def trick_effect(match, case):
    def cards(seat, zone="battlefield"):
        return match.views[seat - 1]["players"][seat - 1][zone]

    def priority(turn=1):
        return (
            match.view["turn"] == turn
            and match.view["phase"] == "MAIN1"
            and match.request["kind"] == "InputPassPriority"
        )

    def finish():
        match.until(lambda: priority() and not match.view["stackItems"])

    match.until(lambda: match.request["kind"] == "ChooseOptions")
    bears = [match.card(s, "Grizzly Bears") for s in range(1, 5)]
    rings = [match.card(s, "Sol Ring") for s in range(1, 5)]
    ingot = match.card(2, "Darksteel Ingot")
    original = match.card(1, "Isamaru, Hound of Konda")
    if case in ("steal", "stun"):
        assert next(c for c in cards(2) if c["id"] == bears[1])["tapped"]
    match.pick(next(o["id"] for o in match.request["options"] if TRICK_CASES[case] in o["label"]))
    match.pick("confirm-cards")
    if case.endswith("after transfer"):
        match.until(lambda: match.request["kind"] == "InputSelectTargets")
        moved, stable = (match.card(s, "Ornithopter") for s in (3, 4))
        match.pick(f"card:{moved}")
        match.pick(f"card:{stable}")
        match.pick("ok")
        match.until(lambda: priority() and match.request["seat"] == 2 and len(match.view["stackItems"]) == 1)
        match.pick("card:" + str(match.card(2, "Merieke Ri Berit")))
        match.until(lambda: match.request["kind"] == "InputSelectTargets")
        match.pick(f"card:{moved}")
        match.until(lambda: len(match.view["stackItems"]) == 1 and any(c["id"] == moved for c in cards(2)))
        finish()
        skipped = next((c for c in cards(2) if c["id"] == moved), None)
        assert skipped is not None, "The target who changed controllers must be skipped"
        assert "Villain" not in skipped["currentType"] and "HASTE" not in skipped["keywords"]
        assert (
            any(c["id"] == stable for c in cards(1))
            if case.startswith("steal")
            else "Ornithopter" in cards(4, "graveyard")
        )
        return
    if case in ("clone", "destroy", "destroy none", "steal", "sweep"):
        match.until(lambda: match.request["kind"] == "InputSelectTargets")
        assert match.request["seat"] == 1
        if case == "clone":
            assert f"card:{bears[1]}" not in match.ids
            match.pick(f"card:{original}")
        elif case == "sweep":
            match.pick("player:" + str(match.view["players"][2]["targetId"]))
        elif case == "destroy none":
            match.pick("ok")
        else:
            chosen = rings if case == "destroy" else bears
            assert f"card:{chosen[0]}" not in match.ids
            match.pick(f"card:{chosen[1]}")
            sibling = ingot if case == "destroy" else match.card(2, "Llanowar Elves")
            assert f"card:{sibling}" not in match.ids, (case, match.ids)
            capture_event(
                "Loki-" + case + "-selected", dict(match.view, awaitingInput=True, request=match.request)
            )
            match.pick(f"card:{chosen[1]}")
            assert f"card:{sibling}" in match.ids
            capture_event(
                "Loki-" + case + "-cleared", dict(match.view, awaitingInput=True, request=match.request)
            )
            match.pick(f"card:{chosen[1]}")
            match.pick(f"card:{chosen[2]}")
            match.pick(f"card:{chosen[3]}")
    match.until(lambda: bool(match.view["stackItems"]))
    if case.startswith("discard"):
        match.until(lambda: match.request["kind"] == "InputSelectEntitiesFromList")
        hand = cards(1, "hand")
        assert len(hand) == 6 and "ok" not in match.ids
        names = ["Lightning Bolt"] if case == "discard instant" else ["Mountain", "Island"]
        for i, name in enumerate(names):
            if i:
                assert "ok" not in match.ids
            match.pick("card:" + str(next(c["id"] for c in hand if c["name"] == name)))
        if match.request["kind"] == "InputSelectEntitiesFromList":
            match.pick("ok")
        finish()
        assert sorted(cards(1, "graveyard")) == sorted(names) and len(cards(1, "hand")) == 6 - len(names)
        return
    finish()
    if case == "clone":
        field = cards(1)
        clones = [c for c in field if c["name"] == "Isamaru, Hound of Konda"]
        assert len(clones) == 3 and all(
            ("Legendary" in c["currentType"]) == (c["id"] == original) for c in clones
        ), [(c["name"], c["currentType"]) for c in field]
        match.until(lambda: priority(2))
        assert match.card(1, "Grizzly Bears") == bears[0]
    elif case in ("destroy", "destroy none"):
        assert [r in [c["id"] for c in cards(i)] for i, r in enumerate(rings, 1)] == (
            [True] * 4 if case == "destroy none" else [True, False, False, False]
        )
        assert all(any(c["name"] == "Darksteel Ingot" for c in cards(i)) for i in range(1, 5))
    elif case == "sweep":
        assert [sum("Creature" in c["currentType"] for c in cards(s)) for s in range(1, 5)] == [3, 2, 0, 2]
    elif case == "steal":
        stolen = [c for c in cards(1) if c["id"] in bears[1:]]
        assert len(stolen) == 3 and all(
            "Villain" in c["currentType"] and "HASTE" in c["keywords"] and not c["tapped"] for c in stolen
        ), [(c["currentType"], c["keywords"]) for c in stolen]
        match.until(lambda: priority(2))
        for i in range(2, 5):
            c = next(c for c in cards(i) if c["id"] == bears[i - 1])
            assert "Villain" not in c["currentType"] and "HASTE" not in c["keywords"]
    elif case == "reveal":
        assert all(any(c["name"] == name for c in cards(1)) for name in ("Island", "Forest"))
        assert sorted(c["name"] for c in cards(1, "hand")) == ["Lightning Bolt", "Mountain"]
    elif case == "stun":

        def stuns(seat):
            return [
                (c["tapped"], sum(x["count"] for x in c["counters"] if x["kind"].lower() == "stun"))
                for c in cards(seat)
                if "Creature" in c["currentType"]
            ]

        assert stuns(1) == [(False, 0)] * 3
        assert all(stuns(i) == [(True, 1)] * 2 for i in range(2, 5)), [stuns(i) for i in range(2, 5)]
        match.until(lambda: priority(2))
        assert all(stuns(i) == [(True, 0)] * 2 for i in range(2, 5))
    elif case == "discount":
        spell = next(c for c in cards(1, "hand") if c["name"] == "Soul-Guide Lantern")
        match.until(lambda: priority() and match.request["seat"] == 1)
        match.pick(f"card:{spell['id']}")
        match.until(lambda: any(c["id"] == spell["id"] for c in cards(1)))
        assert all(not c["tapped"] for c in cards(1) if c["name"] in ("Sol Ring","Darksteel Ingot","Llanowar Elves"))


def heroes_attack(match, loki_seat):
    match.until(lambda: match.request["kind"] == "ChooseOptions")
    match.pick(next(o["id"] for o in match.request["options"] if "壮丽幻象" in o["label"]))
    match.pick("confirm-cards")
    match.until(lambda: match.view["turn"] == 2 and match.request["kind"] == "InputAttack")
    heroes = set(range(1, 5)) - {loki_seat}
    declared = set()
    attackers = []
    for _ in heroes:
        actor = match.request["seat"]
        assert actor in heroes - declared and match.request["kind"] == "InputAttack"
        bear = match.card(actor, "Grizzly Bears")
        assert {int(k.split(":")[1]) for k in match.ids if k.startswith("attack:")} == {bear}
        declared.add(actor)
        attackers.append(bear)
        match.pick(match.attack(bear, loki_seat))
        match.pick("ok")
    match.until(lambda: match.request["kind"] == "InputBlock")
    assert match.request["seat"] == loki_seat
    blocker = match.card(loki_seat, "Grizzly Bears")
    assert all(f"block:{blocker}:{attacker}" in match.ids for attacker in attackers)
    match.pick(f"block:{blocker}:{attackers[0]}")
    match.pick("ok")
    match.until(lambda: match.view["players"][loki_seat - 1]["life"] < 60)
    assert all(v["players"][loki_seat - 1]["life"] == 56 for v in match.views)


def team_priority(match, loki_seat):
    """Check empty-stack rotation and a fresh clockwise response round for every exposed item."""
    match.until(lambda: match.request["kind"] == "ChooseOptions")
    match.pick(next(o["id"] for o in match.request["options"] if "壮丽幻象" in o["label"]))
    match.pick(next(k for k in match.ids if k == "ok" or "confirm" in k))
    match.until(lambda: match.view["turn"] == 2 and match.view["phase"] == "MAIN1"
                and match.request["kind"] == "InputPassPriority")
    heroes = set(range(1, 5)) - {loki_seat}

    def at_priority():
        assert match.request["kind"] == "InputPassPriority", match.request["kind"]
        assert match.view["turn"] == 2 and match.view["phase"] == "MAIN1"
        return match.request["seat"]

    def cast(name):
        seat = at_priority()
        source = next(c for c in match.view["players"][seat-1]["hand"] if c["name"] == name)
        match.pick(f"card:{source['id']}")
        match.until(lambda: match.request["kind"] == "InputPassPriority")

    first = at_priority()
    # An unconfirmed hero may pass the action seat around the table, even a
    # full lap, without sending team priority to Loki or ending the main phase.
    ordered = sorted(heroes)
    for _ in range(3):
        actor = at_priority()
        match.process.stdin.write(json.dumps(dict(type="respond", session=match.name, seat=actor,
            requestId=match.request["requestId"], option="ok", heroHandoff=True)) + "\n")
        match.process.stdin.flush()
        match.next()
        assert at_priority() == ordered[(ordered.index(actor) + 1) % len(ordered)]
    assert at_priority() == first
    match.pick("ok")
    second = at_priority()
    assert first != second and {first, second} <= heroes
    cast("Forest")
    # A land doesn't use the stack. Everyone on the team, including the player
    # who previously declined, can take the team's next sorcery-speed action.
    before_loki = set()
    while at_priority() != loki_seat and len(before_loki) < 4:
        seat = at_priority()
        assert seat not in before_loki
        before_loki.add(seat)
        if len(before_loki) == 3:
            break
        match.pick("ok")
    assert before_loki == heroes, (before_loki, heroes, at_priority())
    opener = at_priority()
    ordered_heroes = sorted(heroes)
    successor = ordered_heroes[(ordered_heroes.index(opener) + 1) % len(ordered_heroes)]
    cast("Ornithopter")
    after_clear = successor
    def expect(seat, stack):
        assert at_priority() == seat, (at_priority(), seat, stack)
        for view in match.views:
            assert view["prioritySeat"] == seat and view["heroAfterStackSeat"] == after_clear
            assert [(x["id"], x["controllerSeat"]) for x in view["stackItems"]] == stack

    def items():
        return [(x["id"], x["controllerSeat"]) for x in match.view["stackItems"]]

    def pass_round(order, stack):
        for seat in order:
            expect(seat, stack)
            match.pick("ok")

    third = (heroes - {opener, successor}).pop()
    original = items()
    expect(loki_seat, original)
    match.pick("ok")
    expect(successor, original)
    cast("Pact of the Titan")
    nested = items()
    assert len(nested) == 2 and nested[1:] == original
    pass_round([loki_seat, third, opener, successor], nested)
    # Loki already passed on the original. The new round permits a real response.
    expect(loki_seat, original)
    cast("Pact of the Titan")
    loki_stack = items()
    assert len(loki_stack) == 2 and loki_stack[1:] == original and loki_stack[0] != nested[0]
    pass_round([((loki_seat - 1 + i) % 4) + 1 for i in range(1, 5)], loki_stack)
    pass_round([loki_seat, successor, third, opener], original)
    assert at_priority() == successor
    assert all(v["prioritySeat"] == successor and v["heroAfterStackSeat"] == 0 for v in match.views)

    # Three different heroes add items; the two Pacts have the same name.
    after_clear = third
    cast("Ornithopter")
    bottom = items()
    pass_round([loki_seat], bottom)
    expect(third, bottom)
    cast("Pact of the Titan")
    middle = items()
    pass_round([loki_seat], middle)
    expect(opener, middle)
    cast("Pact of the Titan")
    top = items()
    assert len(top) == 3 and top[1:] == middle and middle[1:] == bottom
    pass_round([loki_seat, successor, third, opener], top)
    pass_round([loki_seat, opener, successor, third], middle)
    pass_round([loki_seat, third, opener, successor], bottom)
    assert at_priority() == third and not items()


def loki_planes(match, loki_seat):
    heroes = set(range(1, 5)) - {loki_seat}
    rolled = set()
    for _ in range(220):
        v, r = match.view, match.request
        planes = [tuple(c["id"] for c in w["planarCards"]) for w in match.views]
        assert all(p == planes[0] for p in planes)
        if v["turn"] > 0 and r["kind"] == "InputPassPriority":
            assert planes[0], (v["turn"], v["phase"])
        assert all(w["commanderEvent"] == "god-of-mischief" and not w["twoHeadedGiant"] for w in match.views)
        if r["kind"] == "ChooseOptions" and (r.get("sourceCard") or {}).get("name") == "洛基的诡计":
            choice = ("confirm-cards" if r.get("selectedCount") else
                      next(o["id"] for o in r["options"] if "壮丽幻象" in o["label"]))
        elif r["kind"] == "InputPassPriority" and v["turn"] == 2 and v["phase"] == "MAIN1":
            seat = r["seat"]
            die = f"card:{v['planarDieId']}"
            if seat == loki_seat or v["stackCount"]:
                assert die not in match.ids
            if rolled == heroes and not v["stackCount"]:
                assert all(match.views[h-1]["planarDieCost"] == 1 for h in heroes)
                return
            if seat in heroes - rolled and die in match.ids:
                assert v["planarDieCost"] == 0
                rolled.add(seat)
                choice = die
            else:
                choice = "ok"
        else:
            assert v["turn"] <= 2, rolled
            choice = next((key for key in ("keep", "ok", "confirm-amount") if key in match.ids), None)
            if choice is None:
                choice = next(o["id"] for o in r["options"] if not o.get("disabled"))
        match.pick(choice)
    raise AssertionError(rolled)


def private_cards(match, loki_seat, shared):
    match.until(lambda: all(len(p["exileCards"]) >= 2 for p in match.view["players"]))
    def visible(viewer, holder):
        return viewer == holder or (shared and viewer != loki_seat and holder != loki_seat)
    for viewer, view in enumerate(match.views, 1):
        for holder, player in enumerate(view["players"], 1):
            own_hand = match.views[holder-1]["players"][holder-1]["hand"]
            assert own_hand
            assert [c["id"] for c in player["hand"]] == ([c["id"] for c in own_hand] if visible(viewer,holder) else [])
            originals = {c["knownFaceName"] for c in player["exileCards"] if c.get("knownFaceName")}
            expected = {"Lightning Bolt"} if visible(viewer,holder) else set()
            if holder == 2 and visible(viewer,3):
                expected.add("Counterspell")
            assert originals == expected, (viewer,holder,originals,expected)
            for card in player["exileCards"]:
                assert card["faceDown"] and card["name"] == "Face-down card"
                assert card["id"] not in player["usableSourceIds"]
                if not card.get("knownFaceName"):
                    assert not card.get("knownFaceRules") and not card.get("knownFacePrintingKey")
        assert not view["playableExile"]


def team_cast_timing(match, same_caster):
    match.until(lambda: match.request["kind"] == "ChooseOptions")
    match.pick(next(o["id"] for o in match.request["options"] if "壮丽幻象" in o["label"]))
    match.pick(next(k for k in match.ids if k == "ok" or "confirm" in k))
    match.until(lambda: match.view["turn"] == 2 and match.view["phase"] == "MAIN1"
                and match.request["kind"] == "InputPassPriority")
    first = match.request["seat"]
    second = next(seat for seat in range(1, 5) if seat not in (first, 2))
    def spell(seat, name):
        return "card:" + str(next(c["id"] for c in match.views[seat-1]["players"][seat-1]["hand"] if c["name"] == name))
    first_spell, second_spell = spell(first, "Ornithopter"), spell(second, "Pact of the Titan")
    # Deliver two separate seats' choices for the same request in one pipe write.
    # Run the out-of-turn choice first: even arrival order cannot grant priority.
    decision = match.request["requestId"]
    choices = [(second, second_spell), (first, first_spell)]
    match.process.stdin.write("".join(json.dumps(dict(type="respond", session=match.name, seat=seat,
        requestId=decision, option=option, order=[]))+"\n" for seat, option in choices))
    match.process.stdin.flush()
    msg = match.messages.get(timeout=35)
    assert msg["type"] == "rejected" and msg["error"] == "wrong-seat", msg.get("type")
    match.next()
    caster = first if same_caster else second
    match.until(lambda: match.request["kind"] == "InputPassPriority" and match.request["seat"] == caster
                and len(match.view["stackItems"]) == 1)
    assert not any(c["name"] == "Ornithopter" for c in match.view["players"][first-1]["battlefield"])
    if caster != first:
        assert spell(caster, "Ornithopter") not in match.ids
    if same_caster:
        capture_event("Shared-before-pact", match.views[first-1])
    match.pick(spell(caster, "Pact of the Titan"))
    match.until(lambda: len(match.view["stackItems"]) == 2)
    match.until(lambda: any("Giant" in c["currentType"] for c in match.view["players"][caster-1]["battlefield"]))
    assert len(match.view["stackItems"]) == 1
    assert not any(c["name"] == "Ornithopter" for c in match.view["players"][first-1]["battlefield"])
    match.until(lambda: any(c["name"] == "Ornithopter" for c in match.view["players"][first-1]["battlefield"]))
    assert not match.view["stackItems"] and match.view["dayTime"] == "night"
    if same_caster:
        capture_event("Shared-night", match.views[first-1])
    match.until(lambda: match.view["turn"] == 3 and match.view["phase"] == "MAIN1")
    if same_caster:
        capture_event("Shared-day", match.views[first-1])
    assert match.view["dayTime"] == ("day" if same_caster else "night"), (first, caster, match.view["dayTime"])
    if same_caster:
        # Loki takes the next turn without casting; the next team starts at night.
        match.until(lambda: match.request["kind"] == "ChooseOptions")
        match.pick(next(o["id"] for o in match.request["options"] if "秘法欺瞒" in o["label"]))
        match.pick(next(k for k in match.ids if k == "ok" or "confirm" in k))
        match.until(lambda: match.view["turn"] == 4 and match.view["dayTime"] == "night")
        assert match.view["turnSeat"] != 2
        capture_event("Shared-next-night", match.views[first-1])
        def pact_on_stack():
            return any(item.get("source", {}).get("name") == "Pact of the Titan" for item in match.view["stackItems"])
        match.until(pact_on_stack)
        assert not any(m["name"] == "Pact of the Titan" for m in match.view["players"][first-1]["effectMarkers"])
        capture_event("Shared-pact-triggered", match.views[first-1])



def nauctis(match):
    # Seat 1 starts with 19 permanent cards and many instants, seat 2 with 20.
    match.until(lambda: match.view["phase"] == "MAIN1" and match.request["kind"] == "InputPassPriority")
    def names(seat):
        return [m["name"] for m in match.view["players"][seat-1]["effectMarkers"]]
    assert "广袤海域" in names(1) and "雄伟大洋" in names(2), (names(1), names(2))
    assert all("雄伟大洋" not in names(s) for s in (3, 4))
    guide = next(m for m in match.view["players"][1]["effectMarkers"] if m["name"] == "雄伟大洋")
    assert "落坟20" in guide["originalRules"] and "撒饵诱鱼" in guide["originalRules"]
    match.until(lambda: match.view["turn"] == 1 and match.view["phase"] == "MAIN1"
                and match.request["kind"] == "InputPassPriority" and match.request["seat"] == 2
                and any("Shark" in c["currentType"] for c in match.view["players"][1]["battlefield"]))
    shark = next(c for c in match.view["players"][1]["battlefield"] if "Shark" in c["currentType"])
    assert "Shark" in shark["name"] and str(shark["power"]) == str(shark["toughness"]) == "3"
    assert shark["currentColors"] == 8, shark
    capture_event("Nauctis-effect", dict(match.view, awaitingInput=True, request=match.request))
    def cast(name):
        hand = match.view["players"][1]["hand"]
        match.pick("card:" + str(next(c["id"] for c in hand if c["name"] == name)))
    cast("Ornithopter")
    for _ in range(45):
        if match.request["kind"] != "InputPassPriority":
            break
        match.pick("ok")
    # Devour must be optional and let the player actually sacrifice this Shark.
    if match.request["kind"] == "InputConfirm":
        match.pick("ok")
    assert "card:" + str(shark["id"]) in match.ids, (match.request["kind"], match.ids)
    match.pick("card:" + str(shark["id"]))
    for _ in range(18):
        if "深潜" in names(2):
            break
        assert match.view["turn"] == 1 and match.view["phase"] == "MAIN1", (names(2), [(c["name"],c["currentRules"]) for c in match.view["players"][1]["battlefield"]])
        match.pick("ok")
    assert "深潜" in names(2), names(2)
    thopter = next(c for c in match.view["players"][1]["battlefield"] if c["name"] == "Ornithopter")
    assert str(thopter["power"]) == "3" and str(thopter["toughness"]) == "5"
    match.until(lambda: match.view["phase"] == "MAIN1" and match.request["seat"] == 2 and not match.view["stack"])
    cast("Memnite")
    match.until(lambda: any(c["name"] == "Memnite" for c in match.view["players"][1]["battlefield"]))
    assert not any("Shark" in c["currentType"] for c in match.view["players"][1]["battlefield"])
    memnite = next(c for c in match.view["players"][1]["battlefield"] if c["name"] == "Memnite")
    assert not any("Devour" in k for k in memnite["keywords"])
    match.until(lambda: match.request["kind"] == "InputAttack")
    match.pick(match.attack(thopter["id"], 3))
    match.pick(match.attack(memnite["id"], 3))
    match.pick("ok")
    match.until(lambda: match.request["kind"] == "InputBlock" and match.request["seat"] == 3)
    angel = match.card(3, "Serra Angel")
    assert f"block:{angel}:{thopter['id']}" not in match.ids
    assert f"block:{angel}:{memnite['id']}" in match.ids
    match.pick("ok")
    match.until(lambda: match.view["phase"] == "MAIN2")
    assert match.view["players"][2]["life"] == 36 and "深潜" not in names(2)


def nauctis_threshold(match):
    match.until(lambda: match.view["phase"] == "MAIN1" and match.request["kind"] == "InputPassPriority")
    def region():
        return [m["name"] for m in match.view["players"][0]["effectMarkers"]]
    assert "广袤海域" in region() and "雄伟大洋" not in region()
    capture_event("Nauctis-before", match.views[0])
    crypt = match.card(1, "Tormod's Crypt")
    match.pick(f"card:{crypt}")
    match.until(lambda: match.request["kind"] == "InputSelectTargets")
    match.pick("player:" + str(match.view["players"][0]["targetId"]))
    match.until(lambda: len(match.view["players"][0]["graveyard"]) == 0)
    assert "雄伟大洋" in region() and "广袤海域" not in region()
    capture_event("Nauctis-after", match.views[0])
    assert not any("Shark" in c["currentType"] for c in match.view["players"][0]["battlefield"])



def arkenstone(match):
    for active, target in [(1, 2), (2, 1)]:
        match.until(lambda: match.request["kind"] == "InputAttack" and match.request["seat"] == active)
        match.pick(match.attack(match.card(active, "Grizzly Bears"), target))
        match.pick("ok")
        match.until(lambda: match.view["phase"] == "MAIN2")
        players = match.view["players"]
        assert [c["name"] for c in players[active - 1]["emblems"]] == ["阿肯宝石"]
        assert not players[target - 1]["emblems"]
        assert int(players[active - 1]["battlefield"][0]["power"]) == 3
        assert int(players[target - 1]["battlefield"][0]["power"]) == 2
    cards_before = match.view["players"][1]["handCount"]
    match.until(lambda: match.view["turn"] == 3 and match.view["phase"] == "MAIN1")
    assert match.view["players"][1]["handCount"] == cards_before + 1
    for turn, points in [(6, 1), (10, 2)]:
        while match.view["turn"] < turn:
            match.pick("ok")
        match.until(lambda: match.view["phase"] == "MAIN1")
        markers = match.view["players"][1]["effectMarkers"]
        assert any(m.get("markerStatus") == f"胜利点 {points}/3" for m in markers)
    assert finish_with_passes(match) == 2


def finish_with_passes(match):
    # The shared fixture stops at decisions; keep the final authority message here.
    for _ in range(500):
        request = match.request
        assert "ok" in match.ids
        match.process.stdin.write(json.dumps(dict(type="respond", session=match.name, seat=request["seat"],
                                                 requestId=request["requestId"], option="ok", order=[])) + "\n")
        match.process.stdin.flush()
        message = match.messages.get(timeout=35)
        while message and message["type"] not in ("ended", "request", "rejected", "fatal"):
            message = match.messages.get(timeout=35)
        assert message and message["type"] in ("ended", "request"), message
        if message["type"] == "ended":
            winner = message["winnerSeat"]
            assert all(v["commanderEvent"] == match.name and v.get("lokiSeat") == match.view.get("lokiSeat")
                       for v in message["views"])
            return winner
        match.request = message["request"]
        match.ids = {o["id"] for o in match.request["options"] if not o.get("disabled")}
    raise AssertionError("expected a terminal game result")


def loki_finish(match, loki_seat, heroes_win, attacker_name):
    hero = loki_seat % 4 + 1
    match.until(lambda: match.request["kind"] == "ChooseOptions")
    assert match.request["seat"] == match.view["lokiSeat"] == loki_seat
    assert [p["life"] for p in match.view["players"]] == [60] * 4
    match.pick(next(o["id"] for o in match.request["options"] if "壮丽幻象" in o["label"]))
    match.pick(next(k for k in match.ids if k == "ok" or "confirm" in k))
    seat, target = (hero, loki_seat) if heroes_win else (loki_seat, hero)
    match.until(lambda: match.request["kind"] == "InputAttack" and match.request["seat"] == seat)
    attacker = match.card(seat, attacker_name)
    match.pick(match.attack(attacker, target))
    if not heroes_win and attacker_name != "Serra Avatar":
        match.until(lambda: any(p.get("eliminated") and p["seat"] == target for p in match.view["players"]))
        assert [p["seat"] for p in match.view["players"] if p.get("eliminated")] == [target]
        assert all(p["life"] > 0 for p in match.view["players"] if not p.get("eliminated"))
        match.until(lambda: match.view["phase"] == "MAIN1" and match.request["seat"] not in (target, loki_seat))
        return
    winner = finish_with_passes(match)
    assert (winner in range(1, 5) and winner != loki_seat) if heroes_win else winner == loki_seat


def series_party(match, case):
    def choose(prefix):
        options = match.request["options"]
        assert any(prefix in o["label"] for o in options), (prefix, options)
        match.pick(next(o["id"] for o in options if prefix in o["label"]))
        match.pick("confirm-cards")

    if case in ("dragonstorm", "storm burst", "rings"):
        for seat in range(1, 5):
            match.until(lambda: match.request["kind"] == "ChooseOptions")
            assert match.request["seat"] == seat
            names = (["玛尔都","玛尔都","阿布赞","洁斯凯"] if case == "storm burst" else
                     ["铁木尔", "玛尔都", "苏勒台", "洁斯凯"] if case == "dragonstorm"
                     else ["霍比特人", "精灵", "矮人", "刚铎与洛汗"])
            choose(names[seat-1])
    if case == "rings":
        match.until(lambda: match.request["kind"] == "ChooseOptions")
        choose("至尊魔戒")
        markers = match.view["players"][0]["effectMarkers"]
        assert any("已受诱惑" in m.get("markerStatus", "") for m in markers), markers
        assert all(any("Wraith" in c["name"] for c in p["battlefield"]) for p in match.view["players"][1:])
        capture_event(case, match.view)
        for seat in [2,3,4]:
            match.until(lambda: match.request["kind"] == "ChooseOptions")
            assert match.request["seat"] == seat
            choose("精灵三戒")
        marker=match.view["players"][3]["effectMarkers"][0]
        assert "已受诱惑" in marker["markerStatus"] and "精灵 0/3" in marker["markerStatus"]
        match.until(lambda: match.view["turn"]==5 and match.view["players"][0]["life"]==36)
        hands=[p["handCount"] for p in match.view["players"][1:]]
        for _ in range(10):
            if "已受诱惑" not in match.view["players"][0]["effectMarkers"][0]["markerStatus"]: break
            lands=[f"card:{c['id']}" for c in match.view["players"][0]["battlefield"]
                   if c["name"]=="Forest" and not c["tapped"] and f"card:{c['id']}" in match.ids]
            assert match.request["kind"]!="InputPassPriority", match.request["message"]
            match.pick(lands[0] if lands and "Mana" in match.request["kind"] else "ok")
        assert [p["handCount"] for p in match.view["players"][1:]]==[n+1 for n in hands]
        assert "已受诱惑" not in match.view["players"][0]["effectMarkers"][0]["markerStatus"]
        return
    elif case == "storm burst":
        def tally():
            return match.view["players"][0]["effectMarkers"][0]["markerStatus"]
        for count in range(15):
            match.until(lambda: match.view["phase"]=="MAIN1" and match.request["kind"]=="InputPassPriority" and match.request["seat"]==1 and not match.view["stackItems"])
            spell=next(c for c in match.view["players"][0]["hand"] if c["name"]=="Universal Automaton")
            match.pick(f"card:{spell['id']}")
            match.until(lambda: tally()==f"阵营指示物 {count+1} · 龙暴 {count+1}/15")
        match.until(lambda: any(c["name"].startswith("Dragon") for c in match.view["players"][0]["battlefield"]))
        assert tally()=="阵营指示物 0 · 龙暴 0/15"
        dragon=next(c for c in match.view["players"][0]["battlefield"] if c["name"].startswith("Dragon"))
        assert (dragon["power"],dragon["toughness"])==(4,4) and {"HASTE","MOBILIZE","FLYING"} <= set(dragon["keywords"]), dragon
        assert not any(c["name"].startswith("Dragon") for p in match.view["players"][1:] for c in p["battlefield"])
    elif case in ("pizza", "eat pizza"):
        match.until(lambda: any(c["name"] == "神秘披萨" for c in match.view["players"][0]["battlefield"]))
        assert all(any(m["name"] == "披萨派送" for m in p["effectMarkers"]) for p in match.view["players"])
        for turn in range(2,6):
            match.until(lambda: match.view["turn"]==turn and match.view["phase"]=="MAIN1")
        match.until(lambda: match.request["seat"]==1 and match.request["kind"]=="InputPassPriority")
        pizza = match.card(1, "神秘披萨")
        match.pick(f"card:{pizza}")
        assert any("Equip" in o["label"] or "佩带" in o["label"] for o in match.request["options"]), match.request
        if case == "eat pizza":
            life=match.view["players"][0]["life"]
            match.pick(next(o["id"] for o in match.request["options"] if "生命" in o["label"]))
            for _ in range(30):
                if match.view["players"][0]["life"]==life+3: break
                available=[f"card:{c['id']}" for c in match.view["players"][0]["battlefield"]
                           if c["name"]=="Forest" and f"card:{c['id']}" in match.ids]
                match.pick(available[0] if available and "Mana" in match.request["kind"] else "ok")
            owner=match.view["players"][0]
            assert owner["life"]==life+3 and all(c["id"]!=pizza for c in owner["battlefield"]+owner["hand"]+owner["graveyardCards"]+owner["junkyardCards"])
            match.until(lambda: any(c["name"]=="神秘披萨" for c in match.view["players"][0]["battlefield"]))
            return
        match.pick(next(o["id"] for o in match.request["options"] if "Equip" in o["label"] or "佩带" in o["label"]))
        bear = match.card(1,"Grizzly Bears")
        match.until(lambda: f"card:{bear}" in match.ids and "Target" in match.request["kind"])
        match.pick(f"card:{bear}")
        if "card:"+str(match.card(1,"Forest")) in match.ids and "Mana" in match.request["kind"]:
            match.pick("card:"+str(match.card(1,"Forest")))
        match.until(lambda: match.request["kind"]=="InputAttack")
        match.pick(match.attack(bear, 2))
        match.pick("ok")
        match.until(lambda: "送达神秘披萨并翻开奖励" in match.request.get("message",""))
        match.pick("ok")
        if "Target" in match.request["kind"]:
            match.pick(next(o for o in match.ids if o.startswith("card:")))
        match.until(lambda: not any(c["id"]==pizza for c in match.view["players"][0]["battlefield"]))
    else:
        match.until(lambda: match.request["kind"] == "InputAttack")
        attacker = match.card(1, "Grizzly Bears")
        match.pick(match.attack(attacker, 2))
        match.pick("ok")
        match.until(lambda: match.view["phase"] == "MAIN2" and match.request["seat"] == 1)
        board = next(m for m in match.view["players"][0]["effectMarkers"] if "铁木尔" in m["name"])
        assert f"card:{board['id']}" in match.ids, (board, match.ids)
        assert board["markerStatus"] == "阵营指示物 1 · 龙暴 1/15"
        capture_event("clan-action",dict(match.view,request=match.request,awaitingInput=True))
        match.pick(f"card:{board['id']}")
        for _ in range(8):
            if any(match.view["players"][0]["manaPool"]): break
            assert match.request["kind"]!="InputPassPriority", match.request["message"]
            match.pick("ok" if "ok" in match.ids else next(o["id"] for o in match.request["options"] if not o.get("disabled") and o["id"]!="cancel"))
        assert sum(match.view["players"][0]["manaPool"]) == 1, (match.request,match.view["players"][0]["manaPool"])
        assert not any(o["id"]==f"card:{board['id']}" and not o.get("disabled") for o in match.request["options"])
    capture_event(case, match.view)


LOCALES={"frontier":"银行","counter robbery":"银行","buy freedom":"银行","garrison":"驻军营地","saloon":"酒馆","post office":"邮局","general store":"杂货店"}
BLESSINGS={"blood god":1,"rebound god":2,"damage god":3,"growth god":4,"mill god":5}

def quest_party(match, case):
    def marker(seat):
        return next(m for m in match.view["players"][seat-1]["effectMarkers"] if m["name"] in ("英雄任务","寻找内阳奇密理","光雷驿悬赏"))
    def main_phase(seat):
        return match.request["kind"]=="InputPassPriority" and match.view["phase"]=="MAIN1" and match.request["seat"]==seat
    def option(word):
        opts=[o for o in match.request["options"] if not o.get("disabled") and word in o["label"]]
        assert opts,(word,match.request)
        match.pick(opts[0]["id"])
        if "confirm-cards" in match.ids:match.pick("confirm-cards")
    def pay(seat):
        for _ in range(12):
            if match.request["kind"]=="InputPassPriority":return
            if "ok" in match.ids:match.pick("ok");continue
            lands=[c for c in match.view["players"][seat-1]["battlefield"] if c["name"] in ("Forest","Plains") and "card:"+str(c["id"]) in match.ids]
            assert lands,match.request
            match.pick("card:"+str(lands[0]["id"]))
        raise AssertionError("payment never completed")
    def advance_to(predicate):
        for _ in range(700):
            if predicate():return
            if "ok" in match.ids:match.pick("ok")
            elif match.request["kind"]=="ChooseOptions":option(match.request["options"][0]["label"])
            elif match.request["kind"] in ("InputSelectEntitiesFromList","InputSelectCardsFromList","InputSelectCardsFromListPayment","InputSelectMany") or (len(match.ids)==2 and "cancel" in match.ids and any(i.startswith("card:") for i in match.ids)):
                match.pick(next(o["id"] for o in match.request["options"] if not o.get("disabled") and o["id"].startswith("card:")))
            else:raise AssertionError(match.request)
        raise AssertionError("Did not reach expected turn or decision")
    if case=="mill god":advance_to(lambda:all(any(m["name"]=="寻找内阳奇密理" for m in player["effectMarkers"]) for player in match.view["players"]))
    else:match.until(lambda:main_phase(1))
    assert all(marker(i) for i in range(1,5))
    if case in BLESSINGS:
        def cards(seat,zone):
            return match.views[seat-1]["players"][seat-1][zone]
        if case=="rebound god":
            spell=next(c for c in cards(1,"hand") if c["name"]=="Revitalize")
            match.pick("card:"+str(spell["id"]));pay(1)
            advance_to(lambda:any(c["name"]=="Revitalize" for c in match.view["players"][0]["exileCards"]))
            assert match.view["players"][0]["life"]==43
            advance_to(lambda:match.view["players"][0]["life"]==49)
            assert "Revitalize" in match.view["players"][0]["graveyard"]
            return
        if case=="mill god":
            advance_to(lambda:any(c["name"]=="Memnite" for c in cards(1,"battlefield")))
            assert "Darksteel Citadel" in match.view["players"][0]["graveyard"]
            return
        match.until(lambda:match.request["kind"]=="InputAttack")
        before=match.view["players"][1]["life"]
        attacker="Gigantosaurus" if case=="damage god" else "Grizzly Bears"
        match.pick(match.attack(match.card(1,attacker),2))
        if case=="damage god":match.pick(match.attack(match.card(1,"Grizzly Bears"),3))
        match.pick("ok")
        if case=="damage god":
            match.until(lambda:match.view["players"][1]["life"]==before-20 and match.view["players"][2]["life"]==36)
            return
        if case=="blood god":
            match.until(lambda:match.request["kind"]=="InputSelectCardsFromList")
            choices=[o["id"] for o in match.request["options"] if o["id"].startswith("card:")]
            for choice in choices:match.pick(choice)
            advance_to(lambda:any(c["name"]=="Darksteel Citadel" for c in cards(1,"battlefield")))
            assert match.view["players"][1]["life"]<=before-4
            return
        advance_to(lambda:"展示牌库顶的牌" in match.request["message"])
        match.pick("ok")
        advance_to(lambda:any(c["name"]=="Island" and c["tapped"] for c in cards(1,"battlefield")))
        assert any(c["name"]=="Island" and c["tapped"] for c in cards(1,"battlefield"))
        return
    capture_event(case+" action",dict(match.view,request=match.request,awaitingInput=True))
    if case in LOCALES:
        locale=LOCALES[case]
        match.until(lambda:match.request["kind"]=="ChooseOptions")
        option(locale);option(locale)
        match.until(lambda:main_phase(2) and match.view["turn"]==2)
        assert all(locale+" 2" in marker(i)["markerStatus"] for i in range(1,5))
        match.pick("card:"+str(marker(2)["id"]))
        hand_before=match.view["players"][1]["handCount"]
        option("抢劫"+locale)
        if case=="saloon":
            for card in ("Grizzly Bears","Forest"):
                selected="card:"+str(match.card(3,card))
                assert selected in match.ids,match.request
                match.pick(selected)
            if "ok" in match.ids:match.pick("ok")
            advance_to(lambda:all(not c["tapped"] for c in match.view["players"][2]["battlefield"]))
            return
        if case=="general store":
            advance_to(lambda:match.request["kind"]=="InputSelectEntitiesFromList")
            selected="card:"+str(match.card(2,"Grizzly Bears")); match.pick(selected)
            advance_to(lambda:any(c["name"]=="Grizzly Bears" and c["power"]==4 for c in match.view["players"][1]["battlefield"]))
            return
        if case=="post office":
            advance_to(lambda:match.view["players"][1]["handCount"]==hand_before+1)
            assert match.view["turn"]==2
            return
        if case=="counter robbery":
            match.until(lambda:match.request["seat"]==3 and match.request["kind"]=="InputPassPriority")
            hand=match.views[2]["players"][2]["hand"]
            match.pick("card:"+str(next(c["id"] for c in hand if c["name"]=="Stifle")))
            for _ in range(12):
                if len(match.view.get("stack",[]))==2:break
                if "ok" in match.ids:match.pick("ok");continue
                target=next((o["id"] for o in match.request["options"] if not o.get("disabled") and o["id"].startswith("stack:")),None)
                if target:match.pick(target);continue
                island="card:"+str(match.card(3,"Island"))
                assert island in match.ids,match.request
                match.pick(island)
            assert len(match.view["stack"])==2
            match.until(lambda:not match.view["stack"])
            assert "逃犯 · 赏金 2" in marker(2)["markerStatus"] and "银行 0" in marker(1)["markerStatus"]
            assert not any(c["name"]=="Treasure Token" for c in match.view["players"][1]["battlefield"])
            return
        if case=="garrison":
            match.until(lambda:sum(c["name"]=="Mercenary Token" for c in match.view["players"][1]["battlefield"])==2)
            tokens=[c for c in match.view["players"][1]["battlefield"] if c["name"]=="Mercenary Token"]
            assert all(not c.get("currentRules") for c in tokens),tokens
            advance_to(lambda:match.request["kind"]=="InputAttack" and match.request["seat"]==3)
            before=match.view["players"][1]["life"]
            match.pick(match.attack(match.card(3,"Grizzly Bears"),2));match.pick("ok")
            advance_to(lambda:"守法市民" in marker(2)["markerStatus"])
            assert before-match.view["players"][1]["life"]==4
            return
        match.until(lambda:sum(c["name"]=="Treasure Token" and c["tapped"] for c in match.view["players"][1]["battlefield"])==2)
        assert "逃犯 · 赏金 2" in marker(2)["markerStatus"] and "银行 0" in marker(1)["markerStatus"]
        if case=="buy freedom":
            advance_to(lambda:main_phase(2) and "card:"+str(marker(2)["id"]) in match.ids)
            match.pick("card:"+str(marker(2)["id"]))
            for _ in range(20):
                if match.request["kind"]=="InputPassPriority":break
                if match.request["kind"]=="ChooseNumber":
                    match.pick("number-plus");match.pick("number-plus");match.pick("confirm-number");continue
                opts=[o for o in match.request["options"] if not o.get("disabled")]
                value=next((o["id"] for o in opts if o["label"]=="2"),None)
                if value:match.pick(value);continue
                if "ok" in match.ids:match.pick("ok");continue
                lands=[c for c in match.view["players"][1]["battlefield"] if c["name"]=="Forest" and "card:"+str(c["id"]) in match.ids]
                assert lands,match.request
                match.pick("card:"+str(lands[0]["id"]))
            advance_to(lambda:"守法市民" in marker(2)["markerStatus"])
            assert "card:"+str(marker(2)["id"]) not in match.ids
    elif case in ("hero quest","final quest"):
        match.pick("card:"+str(marker(1)["id"]));pay(1)
        match.until(lambda:any(c["name"]=="Hero Token" for c in match.view["players"][0]["battlefield"]))
        assert "card:"+str(marker(1)["id"]) not in match.ids
        match.until(lambda:match.request["kind"]=="InputAttack")
        match.pick(match.attack(match.card(1,"Grizzly Bears"),2));match.pick("ok")
        match.until(lambda:"完成任务" in match.request["message"])
        match.pick("ok")
        match.until(lambda:"任务 1/5" in marker(1)["markerStatus"])
        assert "任务 0/5" in marker(2)["markerStatus"]
        if case=="final quest":
            advance_to(lambda:main_phase(1) and match.view["turn"]==5)
            for spell in ("Ornithopter","Memnite"):
                hand=match.views[0]["players"][0]["hand"]
                match.pick("card:"+str(next(c["id"] for c in hand if c["name"]==spell)))
                advance_to(lambda:main_phase(1) and not match.view["stack"])
            for expected in (2,3,4):
                advance_to(lambda:"完成任务" in match.request["message"])
                assert "任务 "+str(expected-1)+"/5" in marker(1)["markerStatus"]
                match.pick("ok")
                advance_to(lambda:"任务 "+str(expected)+"/5" in marker(1)["markerStatus"])
            advance_to(lambda:match.request["kind"]=="InputAttack" and match.request["seat"]==1)
            match.pick(match.attack(match.card(1,"Hero Token"),2));match.pick("ok")
            advance_to(lambda:"最终首领" in match.request["message"])
            assert finish_with_passes(match)==1
            return
    elif case=="spell route":
        for seat,spell in ((1,"Frogmite"),(2,"Memnite")):
            advance_to(lambda:main_phase(seat) and match.view["turn"]==seat)
            hand=match.views[seat-1]["players"][seat-1]["hand"]
            match.pick("card:"+str(next(c["id"] for c in hand if c["name"]==spell)))
            advance_to(lambda:main_phase(seat) and not match.view["stack"])
            if seat==1:
                match.until(lambda:match.request["kind"]=="ChooseOptions");option("暮影军团")
        advance_to(lambda:main_phase(3) and match.view["turn"]==3)
        assert "暮影军团" in marker(1)["markerStatus"] and "欧拉兹卡" in marker(2)["markerStatus"]
    else:
        for seat in (1,2):
            match.until(lambda:match.request["kind"]=="InputAttack" and match.request["seat"]==seat)
            for i,target in [(0,3),(1,4)]:
                match.pick(match.attack(match.card(seat,"Grizzly Bears",i),target))
            match.pick("ok")
            match.until(lambda:match.request["kind"]=="ChooseOptions")
            if seat==1:option("莽霸联盟")
            else:
                assert not any("莽霸联盟" in o["label"] for o in match.request["options"])
                option("烈阳帝国")
        assert "莽霸联盟" in marker(1)["markerStatus"] and "烈阳帝国" in marker(2)["markerStatus"]
        assert any(c["name"]=="Treasure Token" for c in match.view["players"][0]["battlefield"])
        assert any(c["name"]=="Dinosaur Token" for c in match.view["players"][1]["battlefield"])
        if case=="inner sun":
            for place in ("豹族","塔克尊神"):
                advance_to(lambda:match.request["kind"]=="InputAttack" and match.request["seat"]==1)
                for i,target in [(0,3),(1,4)]:match.pick(match.attack(match.card(1,"Grizzly Bears",i),target))
                match.pick("ok");advance_to(lambda:match.request["kind"]=="ChooseOptions")
                option(place)
                if place=="豹族":
                    card="card:"+str(match.card(1,"Grizzly Bears"))
                    if card in match.ids:match.pick(card)
                    elif "select:0" in match.ids:match.pick("select:0")
                    if "confirm-cards" in match.ids:match.pick("confirm-cards")
            assert any("奇密理祝福 · 塔克尊神"==m["name"] for m in match.view["players"][0]["effectMarkers"])
            bear=next(c for c in match.view["players"][0]["battlefield"] if c.get("power")==6)
            assert {"P1P1","First Strike","Trample"}=={counter["kind"] for counter in bear["counters"]}
            advance_to(lambda:match.request["kind"]=="InputPassPriority" and match.request["seat"]==1)
            spell=next(c for c in match.views[0]["players"][0]["hand"] if c["name"]=="Raise the Alarm")
            match.pick("card:"+str(spell["id"]));pay(1)
            advance_to(lambda:sum(c["name"]=="Soldier Token" for c in match.view["players"][0]["battlefield"])==6)

    capture_event(case,dict(match.view,request=match.request,awaitingInput=True))


def main():
    cp = os.pathsep.join(str(p) for p in (runtime / "classes", runtime / "lib/*"))
    with tempfile.TemporaryDirectory() as temporary:
        folder = Path(temporary)
        fixtures = Path(__file__).with_name("tests")
        subprocess.run(["javac", "--release", "17", "-encoding", "UTF-8", "-cp", cp, "-d", temporary,
                        str(fixtures / "StateBranchFixture.java"), str(fixtures / "CombatKeywordFixture.java")], check=True)
        for mode, case, first in [("heart-of-the-mountain", "stone", 1), ("god-of-mischief", "ally block", 1),
                                  ("tarkir-dragonstorm", "dragonstorm", 1), ("mystery-pizza", "pizza", 1),
                                  ("rings-of-power", "rings", 1),
                                  ("thunder-junction-bounties", "frontier", 1), ("final-fantasy-quests", "hero quest", 1),
                                  ("ixalan-inner-sun", "explore", 1), ("ixalan-inner-sun", "inner sun", 1), ("ixalan-inner-sun", "spell route", 1), ("thunder-junction-bounties", "garrison", 1), ("thunder-junction-bounties", "buy freedom", 1),
                                  *(("thunder-junction-bounties", n, 1) for n in ("post office","general store","saloon")),
                                  ("final-fantasy-quests", "final quest", 1), ("thunder-junction-bounties", "counter robbery", 1), ("tarkir-dragonstorm", "storm burst", 1),
                                  ("mystery-pizza", "eat pizza", 1),
                                  ("god-of-mischief", "shared life", 1), ("god-of-mischief", "heroes win", 2),
                                  ("god-of-mischief", "first turn draws", 4),
                                  ("god-of-mischief", "three heroes attack", 2),
                                  ("god-of-mischief", "trick board", 2),
                                  ("god-of-mischief", "Loki wins", 3), ("god-of-mischief", "hero loses to spell effect", 4),
                                  ("god-of-mischief", "individual poison", 4),
                                  ("god-of-mischief", "team priority", 2),
                                  ("god-of-mischief", "planar hero turns", 3),
                                  ("god-of-mischief", "hero private cards", 2),
                                  ("heart-of-the-mountain", "ordinary private cards", 2),
                                  ("nauctis-grand-marine-preview", "nauctis", 2),
                                  ("nauctis-grand-marine-preview", "nauctis threshold", 1),
                                  ("god-of-mischief", "two hero casts", 2), ("god-of-mischief", "one hero twice", 2),
                                  *(("ixalan-inner-sun", name, 1) for name in BLESSINGS),
                                  *(("god-of-mischief", trick, 1) for trick in TRICK_CASES)]:
            if os.environ.get("MTGB_EVENT_CASE") and case != os.environ["MTGB_EVENT_CASE"]:
                continue
            positions = [{"Battlefield": ["Grizzly Bears"]} for _ in range(4)]
            if case=="damage god":
                positions[0]["Battlefield"].append("Gigantosaurus")
            if case=="growth god":
                positions[0]["Library"]=["Island"]*5
            if case=="blood god":
                positions[1]["Hand"]=["Darksteel Citadel","Opt"]
            if case=="mill god":
                positions[0]["Library"]=["Island"]*3+["Memnite"]+["Island"]*8;positions[0]["Hand"]=["Darksteel Citadel"]
            if case=="rebound god":
                positions[0]["Hand"]=["Revitalize"];positions[0]["Battlefield"]+=["Plains"]*2
            if case=="spell route":
                positions[0]["Battlefield"]+=["Darksteel Citadel"]*4
                positions[0]["Hand"]=["Frogmite"];positions[1]["Hand"]=["Memnite"]
            if case=="saloon":
                positions[2]["Battlefield"].append("Forest"); positions[2]["Tapped"]=["Grizzly Bears","Forest"]
            if case=="buy freedom":positions[1]["Battlefield"]+=["Forest"]*2
            if case=="counter robbery":
                positions[2]["Hand"]=["Stifle"];positions[2]["Battlefield"].append("Island")
            if case=="final quest":
                positions[0]["Hand"]=["Ornithopter","Memnite"];positions[0]["Battlefield"]+=["Forest"]*6
            if case in ("hero quest","final quest"):
                positions[0]["Battlefield"] += ["Forest"]*2
            if case=="inner sun":
                positions[0]["Hand"]=["Raise the Alarm"];positions[0]["Battlefield"]+=["Plains"]*2
            if case in ("explore","inner sun"):
                for position in positions:position["Battlefield"].append("Grizzly Bears")
            if case in ("pizza", "eat pizza"):
                positions[0]["Battlefield"] += ["Forest","Forest","Forest"]
            if case == "rings":
                positions[0]["Battlefield"] += ["Forest","Forest"]
            if case == "storm burst":
                positions[0]["Battlefield"].append("Foundry Inspector")
                positions[0]["Hand"] = ["Universal Automaton"]*15
            if case in TRICK_CASES:
                positions = trick_position(case)
            if case == "first turn draws":
                positions[first-1]["Battlefield"].append("Subversion")
                for position in positions:
                    position["Library"] = ["Slaughter Pact"]
            if case == "nauctis":
                positions[0]["Graveyard"] = ["Island"] * 19 + ["Opt"] * 4
                positions[1]["Graveyard"] = ["Forest"] * 20
                positions[1]["Hand"] = ["Ornithopter", "Memnite"]
                positions[1]["Battlefield"].append("Fervor")
                positions[2]["Battlefield"].append("Serra Angel")
            if case == "nauctis threshold":
                positions[0]["Graveyard"] = ["Forest"] * 19 + ["Opt"] * 2
                positions[0]["Battlefield"].append("Tormod's Crypt")
            if case in ("team priority", "two hero casts", "one hero twice"):
                for position in positions:
                    position["Hand"] = ["Forest", "Ornithopter", "Pact of the Titan"]
            if case.endswith("private cards"):
                for position, name in zip(positions, ["Mountain","Forest","Island","Plains"]):
                    position["Hand"] = [name]
            if case == "heroes win":
                positions[first % 4]["Battlefield"].append("Phage the Untouchable")
            if case == "Loki wins":
                positions[first-1]["Battlefield"].append("Serra Avatar")
            if case == "hero loses to spell effect":
                positions[first-1]["Battlefield"].append("Phage the Untouchable")
                positions[(first + 1) % 4]["Battlefield"].append("Platinum Angel")
            if case == "individual poison":
                positions[first-1]["Battlefield"].append("Blightsteel Colossus")
            config = dict(session=mode, formatId="commander", commanderEvent=mode, firstPlayerSeat=first, seed=4,
                          startingLife=40, auditDir=temporary, decks=[combat["DECK"]] * 4,
                          positions=positions)
            if case in BLESSINGS:config["ixalanBlessing"]=BLESSINGS[case]
            if case == "planar hero turns":
                config["planechase"] = True
            if case.endswith("private cards"):
                config["privateExileFixture"] = True
            if case in ("two hero casts", "one hero twice"):
                config["startAtNight"] = True
            start = folder / "start.json"
            start.write_text(json.dumps(config), encoding="utf8")
            with (folder / "engine.log").open("w", encoding="utf8") as log, subprocess.Popen(
                [str(runtime / "jre/bin/java"), "-Xmx400m", "-XX:ActiveProcessorCount=3", "-Djava.awt.headless=true",
                 "-cp", temporary + os.pathsep + cp, "mtgb.bridge.CombatKeywordFixture", str(runtime / "assets"), str(start)],
                cwd=runtime / "assets", env=dict(os.environ, APPDATA=temporary, LOCALAPPDATA=temporary),
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, encoding="utf8", text=True
            ) as process:
                try:
                    match = combat["Match"](process, mode, folder)
                    if case in BLESSINGS or case in LOCALES or case in ("hero quest","explore","inner sun","final quest","spell route"):
                        quest_party(match,case)
                    elif case in ("dragonstorm", "storm burst", "pizza", "eat pizza", "rings"):
                        series_party(match, case)
                    elif case in TRICK_CASES:
                        trick_effect(match, case)
                    elif case == "nauctis":
                        nauctis(match)
                    elif case == "nauctis threshold":
                        nauctis_threshold(match)
                    elif case in ("two hero casts", "one hero twice"):
                        team_cast_timing(match, case == "one hero twice")
                    elif case == "first turn draws":
                        first_turn_draws(match, first)
                    elif case == "trick board":
                        trick_board(match, first)
                    elif case.endswith("private cards"):
                        private_cards(match, first, case == "hero private cards")
                    elif case == "team priority":
                        team_priority(match, first)
                    elif case == "planar hero turns":
                        loki_planes(match, first)
                    elif case == "three heroes attack":
                        heroes_attack(match, first)
                    elif case == "stone":
                        arkenstone(match)
                    elif case == "individual poison":
                        loki_finish(match, first, False, "Blightsteel Colossus")
                    elif case in ("heroes win", "Loki wins", "hero loses to spell effect"):
                        loki_finish(match, first, case == "heroes win",
                                    "Serra Avatar" if case == "Loki wins" else "Phage the Untouchable")
                    else:
                        loki(match, case == "ally block")
                except Exception:
                    log.flush()
                    print((folder / "engine.log").read_text("utf8", errors="replace")[-4500:], flush=True)
                    raise
                finally:
                    if process.poll() is None:
                        process.kill()
            print("PASS", mode, case, flush=True)


if __name__ == "__main__":
    main()
