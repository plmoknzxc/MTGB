"""Reproduce seeded human/AI protocol failures and play past them.

Set MTGB_SA_WORKER (and MTGB_SA_PRINTINGS for a raw build), then run
python -B Tools/SaBridge/stress_replay_smoke.py --output .tools/sa-validation/replay
The fixtures contain generated lists and one seat's actions, never room captures.
"""
import argparse
import json
from hashlib import sha256
from pathlib import Path

from stress_protocol import WORKER, play, require, save


FIXTURES = Path(__file__).resolve().parent / "data" / "stress-regressions.json"


def replay_inputs(name, case):
    # Preserve registration order. A changed object ID must fail the replay,
    # not silently select a different card with the same name.
    decks = []
    for deck in case["decks"]:
        seats_cards = {}
        for zone, counts in deck.items():
            if zone in ("planes", "schemes"):
                seats_cards[zone] = list(counts)
                continue
            rows = []
            for printing, count in counts.items():
                code, number = printing.split("/", 1)
                rows.append(dict(setCode=code, collectorNumber=number, count=count))
            seats_cards[zone] = rows
        decks.append(seats_cards)
    actor = case["firstPlayerSeat"]
    start = dict(session="regression-" + name, seed=case["seed"], formatId=case["formatId"],
                 startingLife=case["startingLife"], firstPlayerSeat=actor, decks=decks,
                 aiSeats=[i for i in range(1, len(decks) + 1) if i != actor], twoHeadedGiant=False)
    # Routine passes are omitted. Lists encode the order for submit-order.
    actions = []
    for i in range(1, case["steps"] + 1):
        choice = case["responses"].get(str(i), "ok")
        cmd = dict(type="respond", requestId=i, seat=actor, option=choice)
        if isinstance(choice, list):
            cmd.update(option="submit-order", order=choice)
        actions.append(cmd)
    return start, actions


def exercise(name, case, folder):
    start, actions = replay_inputs(name, case)
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / "start.json"
    save(path, start)
    crossed = False

    def check(step, request, view):
        nonlocal crossed
        if step == len(actions):
            require(request is not None, "game ended before the expected prompt")
            options = {o["id"]: o for o in request["options"] if not o.get("disabled")}
            if name == "compelled-attack":
                require(request["kind"] == "InputAttack" and "attack-all" in options
                        and "ok" not in options, "expected mandatory attacks with a legal full team")
            elif name == "silent-arbiter":
                require(request["kind"] == "InputBlock" and "ok" not in options
                        and sum(k.startswith("block-remove:") for k in options) == 4,
                        "expected too many blockers for Silent Arbiter")
            elif name == "temporary-plane":
                require(request["kind"] == "OrderAbilities", "missing temporary plane trigger")
                sources = [o["ability"]["source"] for k, o in options.items() if k.startswith("order:")]
                require(any(s.get("markerKind") == "plane" and s["name"] == "Llanowar"
                            and s["id"] == 653 for s in sources), "missing original Llanowar trigger")
                require(all(s["id"] != 653 for s in view["planarCards"]), "temporary plane restored")
                crossed = True
            elif name == "departed-plane":
                require(request["kind"] == "OrderAbilities", "missing planar order")
                sources = [o["ability"]["source"] for k, o in options.items() if k.startswith("order:")]
                require(len(sources) == 2 and all(s["markerKind"] == "plane" for s in sources)
                        and {s["printingKey"] for s in sources} == {"WHO/579", "PC2/OPC223"},
                        "expected both the delayed and current planar triggers")
                require([p["printingKey"] for p in view["planarCards"]] == ["PC2/OPC223"],
                        "ordering must not reveal the planar deck or restore the previous plane")
                crossed = True
            elif name == "initiative":
                require(request["kind"] == "OrderAbilities", "missing upkeep order")
                abilities = [o["ability"] for k, o in options.items() if k.startswith("order:")]
                require(len(abilities) == 2 and any(
                    a["source"].get("markerKind") == "dungeon" and "先制" in a["description"]
                    for a in abilities), "missing Undercity initiative marker")
                require(any(a["source"]["name"] == "Midnight Banshee" for a in abilities),
                        "missing simultaneous upkeep trigger")
                crossed = True
            elif name == "vial-smasher":
                modes = [o["label"] for k, o in options.items() if k.startswith("choice:")]
                require(len(modes) == 1 and "对手" in modes[0] and "鹏洛客" not in modes[0],
                        "unexpected Vial Smasher choice without an opposing planeswalker")
            elif name == "tayam":
                labels = [o["label"] for k, o in options.items() if k.startswith("choice:")]
                require(len(labels) == 2 and any("警戒" in s for s in labels)
                        and any("+1/+1" in s for s in labels), "missing counter payment options")
                crossed = True
        if name == "compelled-attack" and step == len(actions) + 1:
            ids = {o["id"] for o in request["options"] if not o.get("disabled")}
            require("ok" in ids and sum(k.startswith("attack-remove:") for k in ids) == 10,
                    "full attack command should propose a legal team of all ten attackers")
            crossed = True
        if name == "silent-arbiter" and step == len(actions) + 3:
            ids = {o["id"] for o in request["options"] if not o.get("disabled")}
            require("ok" in ids and sum(k.startswith("block-remove:") for k in ids) == 1,
                    "expected exactly one legal blocker after undo")
            crossed = True
        if name == "vial-smasher" and len(actions) < step <= len(actions) + 4:
            # The Chain Veil is a four-mana first spell. Verify actual damage.
            crossed |= [p["life"] for p in view["players"]] == [25, 21]

    game = play(path, 120, actions, observe=check)
    save(folder / "game.json", game)
    require(game["status"] == "ended", game.get("stderr") or game.get("error", "incomplete game"))
    require(game["moves"][:len(actions)] == actions, "replay prefix changed")
    require(crossed, "missing expected interaction or result")
    return dict(passed=True, seed=start["seed"], seats=len(start["decks"]),
                replayed=len(actions), steps=game["steps"], winners=game["winners"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    output = parser.parse_args().output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    cases = json.loads(FIXTURES.read_bytes())
    require(set(cases) == {"initiative", "vial-smasher", "tayam", "departed-plane",
                           "temporary-plane", "compelled-attack", "silent-arbiter"},
            "incomplete regression suite")
    digest = sha256(WORKER.read_bytes()).hexdigest()
    results = {}
    for name, case in cases.items():
        try:
            results[name] = exercise(name, case, output / name)
        except (RuntimeError, KeyError, ValueError) as exc:
            results[name] = dict(passed=False, error=str(exc))
        print(name, results[name], flush=True)
    require(sha256(WORKER.read_bytes()).hexdigest() == digest, "worker changed during replay")
    save(output / "results.json", dict(worker=digest, results=results))
    return int(any(not row["passed"] for row in results.values()))


if __name__ == "__main__":
    raise SystemExit(main())
