"""Exercise the packaged engine through its normal priority, choice and concession inputs."""
import argparse
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
combat = runpy.run_path(str(HERE / "Test-FourCombatRestrictions.py"))
URO = "Uro, Titan of Nature's Wrath"
POSITIONS = {
    "copy": [{"Hand": ["Pact of the Titan", "Gut Shot"]},
             {"Hand": ["Twincast", "Gut Shot"], "Battlefield": ["Island"] * 2}],
    "depart": [{"Hand": ["Rise of the Dark Realms"], "Battlefield": ["Swamp"] * 9,
                "Graveyard": ["Clone"]}, {}, {"Graveyard": ["Air Elemental"]},
               {"Battlefield": ["Grizzly Bears"]}],
    "forest": [{"Battlefield": ["Horned Turtle"]}, {}],
    "ordinary": [{"Battlefield": ["Horned Turtle"]}, {}],
    "uro-decline": [{"Battlefield": [URO, "Island"]}, {}],
    "uro-accept": [{"Battlefield": [URO, "Island"]}, {}],
}


def hand_id(match, name):
    player = match.view["players"][match.request["seat"] - 1]
    card = next(card for card in player["hand"] if card["name"] == name)
    return "card:" + str(card["id"])


def priority(match):
    return match.request["kind"] == "InputPassPriority"


def copy(match):
    match.until(lambda: priority(match) and match.view["phase"] == "MAIN1")
    match.pick(hand_id(match, "Pact of the Titan"))
    match.until(lambda: priority(match) and match.request["seat"] == 2)
    match.pick(hand_id(match, "Twincast"))
    match.pick(next(key for key in match.ids if key.startswith("stack:")))
    match.until(lambda: priority(match) and any(row["copied"] for row in match.view["stackItems"]))
    rows = match.view["stackItems"]
    stack = [(row["source"]["name"], row["controllerSeat"], row["copied"]) for row in rows]
    assert stack == [("Pact of the Titan", 2, True), ("Pact of the Titan", 1, False)], stack
    assert match.request["seat"] == match.view["turnSeat"] == 1, (match.request["seat"], stack)
    match.until(lambda: priority(match) and len(match.view["stackItems"]) == 1)
    assert match.request["seat"] == 1 and not match.view["stackItems"][0]["copied"]
    match.until(lambda: priority(match) and not match.view["stackItems"])
    giants = [sum("Giant" in c["name"] for c in p["battlefield"]) for p in match.view["players"]]
    assert giants == [1, 1], giants
    return dict(firstPriorityAfterCopy=1, firstPriorityAfterCopyResolved=1, stack=stack, giants=giants)


def depart(match):
    match.until(lambda: priority(match) and match.view["phase"] == "MAIN1")
    match.pick(hand_id(match, "Rise of the Dark Realms"))
    match.until(lambda: match.request["kind"] == "InputConfirm")
    assert match.request["seat"] == 1 and match.view["stackItems"][0]["source"]["name"] == "Rise of the Dark Realms"
    match.process.stdin.write(json.dumps(dict(type="concede", session=match.name, seat=3)) + "\n")
    match.process.stdin.flush()
    match.next()
    match.until(lambda: priority(match) and not match.view["stackItems"])
    players = match.view["players"]
    assert [p["seat"] for p in players if p.get("eliminated")] == [3]
    for player in players:
        for card in player["battlefield"]:
            assert card["ownerSeat"] != 3, (player["seat"], card["name"])
    # Clone entered and copied the fourth player's bear.
    assert any(c["name"] == "Grizzly Bears" and c["ownerSeat"] == 1 for c in players[0]["battlefield"])
    assert any(c["name"] == "Grizzly Bears" and c["ownerSeat"] == 4 for c in players[3]["battlefield"])
    return dict(eliminatedSeat=3, eliminatedOwnerPermanents=0, cloneCopied="Grizzly Bears")


def attack(match, case):
    uro = case.startswith("uro-")
    match.until(lambda: match.request["kind"] == "InputAttack" and match.request["seat"] == 1)
    players = match.view["players"]
    land_count = len(players[0]["battlefield"])
    assert players[1]["life"] == 20
    if uro:
        assert (players[0]["life"], players[0]["handCount"], players[0]["libraryCount"]) == (20, 0, 60)
    else:
        turtle = players[0]["battlefield"][0]
        assert (turtle["power"], turtle["toughness"]) == (1, 4)
        assert [p["name"] for p in match.view.get("planarCards", [])] == (
            ["The Great Forest"] if case == "forest" else [])
    match.pick(match.attack(match.card(1, URO if uro else "Horned Turtle")))
    if uro:
        match.until(lambda: match.request["kind"] not in ("InputPassPriority", "InputAttack", "InputBlock"))
        # The only optional action must follow both mandatory effects.
        player = match.view["players"][0]
        assert (player["life"], player["handCount"], player["libraryCount"]) == (23, 1, 59), match.request
        assert match.request["kind"] == "InputSelectEntitiesFromList"
        plains = hand_id(match, "Plains")
        assert {plains, "cancel"} <= match.ids
        match.pick("cancel" if case == "uro-decline" else plains)
    match.until(lambda: priority(match) and match.view["phase"] == "MAIN2")
    player, defender = match.view["players"]
    if uro:
        accepted = case == "uro-accept"
        assert (player["life"], player["libraryCount"], player["handCount"], len(player["battlefield"])) == (
            23, 59, 0 if accepted else 1, land_count + int(accepted)), player["handCount"]
        return dict(life=player["life"], library=player["libraryCount"], hand=player["handCount"], landPlayed=accepted)
    damage = 20 - defender["life"]
    assert damage == (4 if case == "forest" else 1), damage
    return dict(damage=damage, defenderLife=defender["life"])


def run(case, runtime, classes, temp):
    positions = POSITIONS[case]
    basic_deck = {"cards": [{"setCode": "10E", "collectorNumber": "364", "count": 60}]}
    cfg = dict(session=case, formatId="none", seed=4, firstPlayerSeat=1, startingLife=20,
               decks=[basic_deck] * len(positions), positions=positions)
    if case == "depart":
        cfg.update(formatId="commander", decks=[combat["DECK"]] * 4)
    if case == "forest":
        cfg.update(planechase=True, fixturePlane="The Great Forest")
    start = temp / (case + ".json")
    start.write_text(json.dumps(cfg), encoding="utf8")
    cp = os.pathsep.join(map(str, (classes, runtime / "classes", runtime / "lib/*")))
    args = [str(runtime / "jre/bin/java"), "-Xmx384m", "-XX:ActiveProcessorCount=2",
            "-Djava.awt.headless=true", "-cp", cp, "mtgb.bridge.ResolutionFixture", str(runtime / "assets"), str(start)]
    with (temp / (case + ".log")).open("w", encoding="utf8") as log, subprocess.Popen(
            args, cwd=runtime / "assets", env=dict(os.environ, APPDATA=str(temp), LOCALAPPDATA=str(temp)),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=log, text=True, encoding="utf8") as proc:
        try:
            match = combat["Match"](proc, case, temp)
            if case == "copy":
                return copy(match)
            if case == "depart":
                return depart(match)
            return attack(match, case)
        finally:
            proc.kill()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--runtime", type=Path, default=combat["RT"])
    parser.add_argument("--classes", type=Path, help="Use precompiled test fixtures on a packaged JRE")
    parser.add_argument("--report", type=Path)
    parser.add_argument("cases", nargs="*")
    args = parser.parse_args()
    runtime = args.runtime.resolve()
    results = {}
    with tempfile.TemporaryDirectory() as folder:
        temp = Path(folder)
        classes = (args.classes or temp).resolve()
        if not args.classes:
            cp = os.pathsep.join(map(str, (runtime / "classes", runtime / "lib/*")))
            subprocess.run(["javac", "-encoding", "UTF-8", "-cp", cp, "-d", str(classes),
                            str(HERE / "tests/StateBranchFixture.java"), str(HERE / "tests/ResolutionFixture.java")], check=True)
        for case in args.cases or POSITIONS:
            results[case] = run(case, runtime, classes, temp)
            print(case, json.dumps(results[case]), flush=True)
    if args.report:
        args.report.write_text(json.dumps(results, indent=2) + "\n", encoding="utf8")
