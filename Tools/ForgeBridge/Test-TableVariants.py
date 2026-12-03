"""Production bridge integration for Planechase and Two-Headed Giant."""
import json
import os
import runpy
import subprocess
import tempfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
RT = TOOLS.parents[1] / "ForgeRuntime"
Match = runpy.run_path(str(TOOLS / "Test-FourCombatRestrictions.py"))["Match"]


def turns(match, planechase, giant):
    active = {}
    rolls = set()
    for _ in range(240):
        r, v = match.request, match.view
        assert len(match.views) == (4 if giant else 2)
        assert all(w["twoHeadedGiant"] == giant and w["planechase"] == planechase for w in match.views)
        if planechase:
            # These decks contain only basic lands. Rotating the planar controller
            # must never disclose the planar deck through an ownership notice.
            assert all(n["kind"] != "ownership" for w in match.views for n in w["notices"])
        if not planechase:
            assert all(not w.get("planarCards") and not w.get("planarDieId") for w in match.views)
        if r["kind"] == "InputPassPriority" and v["phase"] == "MAIN1":
            turn = v["turn"]
            active[turn] = v["turnSeat"]
            if planechase:
                planes = [tuple(c["id"] for c in w["planarCards"]) for w in match.views]
                assert planes[0] and all(p == planes[0] for p in planes)
                die = "card:" + str(v.get("planarDieId", -1))
                identity = (turn, r["seat"])
                if identity in rolls:
                    assert v["planarDieCost"] >= 1, (identity, v["planarDieCost"])
                if identity not in rolls and v["stackCount"] == 0 and die in match.ids:
                    assert v["planarDieCost"] == 0, (identity, v["planarDieCost"])
                    rolls.add(identity)
                    match.pick(die)
                    continue
            if giant and planechase and turn >= 3:
                assert {(1,1), (1,2), (2,3), (2,4)} <= rolls, rolls
            if len(active) >= 3 and (not planechase or len(rolls) >= (4 if giant else 2)):
                seats = list(active.values())
                if giant:
                    assert [(s-1)//2 for s in seats[:3]] == [0, 1, 0], seats
                else:
                    assert seats[:3] == [1, 2, 1], seats
                return
        pick_default(match)
    raise AssertionError((active, rolls))


def pick_default(match):
    for option in ("keep", "ok", "confirm-amount"):
        if option in match.ids:
            match.pick(option)
            return
    for o in match.request["options"]:
        if not o.get("disabled") and o["id"].startswith(("card:", "amount-add:")):
            match.pick(o["id"])
            return
    raise AssertionError((match.request["kind"], match.ids))


def paid_roll(match):
    # Seat four leads the second team. Roll twice with one head and once
    # with its teammate; actual payment must use the rolling player's land.
    rolls = {3: 0, 4: 0}
    for _ in range(170):
        v, r = match.view, match.request
        assert v["turn"] <= 1, (rolls, v["turn"], r["kind"])
        if r["kind"] == "InputPassPriority" and v["phase"] == "MAIN1":
            assert v["turnSeat"] in (3, 4) and v["firstPlayerSeat"] == 4, v["turnSeat"]
            planes = [[c["id"] for c in w["planarCards"]] for w in match.views]
            assert planes[0] and all(p == planes[0] for p in planes)
            seat = r["seat"]
            die = f"card:{v.get('planarDieId', -1)}"
            if rolls == {3: 1, 4: 2} and not v["stackCount"]:
                assert [w["planarDieCost"] for w in match.views] == [0, 0, 1, 2]
                for player in v["players"]:
                    land = next(c for c in player["battlefield"] if c["name"] == "Forest")
                    assert land["tapped"] == (player["seat"] == 4), player["seat"]
                return
            if seat in (1, 2) or v["stackCount"]:
                assert die not in match.ids, (seat, v["stackCount"])
            elif rolls[seat] < (2 if seat == 4 else 1) and die in match.ids:
                assert v["planarDieCost"] == rolls[seat], (seat, v["planarDieCost"], rolls)
                rolls[seat] += 1
                match.pick(die)
                continue
        if "Mana" in r["kind"]:
            assert r["seat"] == 4 and rolls[4] == 2
            land = f"card:{match.card(4, 'Forest')}"
            match.pick(land if land in match.ids else "ok")
        else:
            pick_default(match)
    raise AssertionError(rolls)


def finish_planar_game(match, giant):
    # The second team may physically hold the shared planes when a game ends.
    for _ in range(240):
        if (match.view["turnSeat"] == (3 if giant else 2) and match.view["phase"] == "MAIN1"
                and match.request["kind"] == "InputPassPriority"):
            break
        pick_default(match)
    else:
        raise AssertionError("Did not reach the second side's main phase")
    match.process.stdin.write(json.dumps(dict(type="concede", session=match.name, seat=1)) + "\n")
    match.process.stdin.flush()
    while True:
        msg = match.messages.get(timeout=35)
        assert msg and msg["type"] not in ("fatal", "rejected"), msg
        if msg["type"] == "ended":
            assert msg["winnerSeat"] in ((3, 4) if giant else (2,)), msg["winnerSeat"]
            assert msg["matchOwnership"] == [], msg["matchOwnership"]
            return


def combat(match):
    match.until(lambda: match.request["kind"] == "InputAttack" and match.request["seat"] == 1)
    life = [p["life"] for p in match.view["players"]]
    assert life == [32, 32, 28, 28], life
    attacker = match.card(1, "Boggart Brute")
    assert match.attack(attacker, 2) not in match.ids
    match.pick(match.attack(attacker, 3))
    blocked = set()
    for _ in range(90):
        seat = match.request["seat"]
        if match.request["kind"] == "InputBlock" and seat not in blocked:
            bear = match.card(seat, "Grizzly Bears")
            match.pick(f"block:{bear}:{attacker}")
            assert not match.request["combatDeclaration"].get("issue"), match.request["combatDeclaration"]
            blocked.add(seat)
        elif match.view["phase"] == "MAIN2":
            assert blocked == {3, 4}, blocked
            assert attacker not in [c["id"] for p in match.view["players"] for c in p["battlefield"]]
            assert life == [p["life"] for p in match.view["players"]]
            return
        else:
            pick_default(match)
    raise AssertionError(blocked)


def run(case, temp, cp):
    folder = temp / case
    folder.mkdir()
    is_combat = case == "combat"
    commander = case == "commander-giant"
    paid = case == "paid-roll"
    giant, planes = commander or paid or case in ("giant", "combined", "combat"), paid or case in ("planes", "combined")
    players = 4 if giant else 2
    deck = {"cards": [{"setCode": "10E", "collectorNumber": "364", "count": 60}]}
    if commander:
        deck["cards"][0]["count"] = 99
        deck["commanders"] = [{"setCode": "CHK", "collectorNumber": "19", "count": 1}]
    config = dict(session=case, formatId="commander" if commander else "none", seed=7, firstPlayerSeat=1,
                  startingLife=30 if giant else 20, twoHeadedGiant=giant,
                  planechase=planes, decks=[deck] * players, auditDir=str(folder))
    if is_combat:
        config["positions"] = [{"Battlefield": names} for names in
                               (["Subversion", "Boggart Brute"], [], ["Grizzly Bears"], ["Grizzly Bears"])]
    if paid:
        config.update(firstPlayerSeat=4, positions=[{"Battlefield": ["Forest"]} for _ in range(4)])
    start = folder / "start.json"
    start.write_text(json.dumps(config), encoding="utf8")
    main = "mtgb.bridge." + ("CombatKeywordFixture" if is_combat or paid else "ForgeBridge")
    args = [str(RT / "jre/bin/java"), "-Xmx720m", "-XX:ActiveProcessorCount=4",
            "-Djava.awt.headless=true", "-Dfile.encoding=UTF-8"]
    if not (is_combat or paid):
        args.append("-Dmtgb.bridge.lazyCatalog=true")
    with (folder / "engine.log").open("w", encoding="utf8") as log, subprocess.Popen(
            args + ["-cp", cp, main, str(RT / "assets"), str(start)],
            cwd=RT / "assets", env=dict(os.environ, APPDATA=str(folder), LOCALAPPDATA=str(folder)),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, text=True, encoding="utf8") as process:
        try:
            match = Match(process, case, folder)
            if commander:
                match.until(lambda: match.request["kind"] == "InputPassPriority")
                for view in match.views:
                    assert all(p["life"] == 60 and len(p["commanders"]) == 1 for p in view["players"])
            if paid:
                paid_roll(match)
            elif is_combat:
                combat(match)
            else:
                turns(match, planes, giant)
                if planes:
                    finish_planar_game(match, giant)
            print("PASS", case, flush=True)
        finally:
            process.kill()
            process.wait()


if __name__ == "__main__":
    import sys
    with tempfile.TemporaryDirectory() as name:
        temp = Path(name)
        cp = os.pathsep.join(map(str, (temp, RT / "classes", RT / "lib/*")))
        subprocess.run(["javac", "-encoding", "UTF-8", "-cp", cp, "-d", str(temp),
                        str(TOOLS / "tests/CombatKeywordFixture.java"),
                        str(TOOLS / "tests/StateBranchFixture.java")], check=True)
        for case in (sys.argv[1:] or ["duel", "combat", "planes", "giant", "combined", "commander-giant", "paid-roll"]):
            run(case, temp, cp)
