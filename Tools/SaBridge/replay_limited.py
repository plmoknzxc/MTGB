"""Play an exported Unity draft pairing on one worker, in both seat orders."""
import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path
from printing_smoke import deck
from smoke import duel


def read_decks(sample):
    pools = {}
    for line in sample.read_text(encoding="utf-8-sig").splitlines():
        seat, zone, key, count = line.split()
        if zone not in ("main", "side") or int(count) < 1:
            raise ValueError(line)
        pool = pools.setdefault(int(seat), {"main":Counter(), "side":Counter()})
        pool[zone][key] += int(count)
    if len(pools) != 2:
        raise ValueError("Expected two exported seats")
    result = []
    for seat, pool in sorted(pools.items()):
        if sum(pool["main"].values()) < 40:
            raise ValueError(f"Invalid main deck size for seat {seat}")
        result.append(dict(**deck(pool["main"]), sideboard=deck(pool["side"])["cards"]))
    return result


class Driver:
    """Use legal visible actions only. Seat two is the worker's own bot."""
    def __init__(self, watch=(), play_responses=False, play_graveyard=False):
        self.play_graveyard = play_graveyard
        self.play_responses = play_responses
        self.watch = set(watch)
        self.observed = {"stack":set(), "battlefield":set()}
        if play_graveyard:
            self.observed["graveyard_cast"] = set()
        self.kinds = Counter()
        self.trace = hashlib.sha256()
        self.played = set()
        self.choices = set()
        self.block_attempts = set()
        self.forced_block = False

    def choose(self, req, view):
        action = self.select(req, view)
        if self.watch:
            # Public evidence only. A stack sighting alone doesn't imply resolution.
            self.observed["stack"].update(self.watch.intersection(
                (item.get("source") or {}).get("printingKey") for item in view["stackItems"]))
            if self.play_graveyard:
                self.observed["graveyard_cast"].update(self.watch.intersection(
                    (item.get("source") or {}).get("printingKey") for item in view["stackItems"]
                    if item.get("kind") == "spell" and item.get("castFrom") == "Graveyard"))
            self.observed["battlefield"].update(self.watch.intersection(
                card.get("printingKey") for p in view["players"] for card in p["battlefield"]))
        # Compare actual decisions and the acting seat's view without logging hands.
        frame = json.dumps([req, view, action], sort_keys=True, separators=(",", ":"))
        self.trace.update((frame + "\n").encode("utf-8"))
        return action

    def select(self, req, view):
        kind = req["kind"]
        self.kinds[kind] += 1
        options = {o["id"]:o for o in req["options"] if not o.get("disabled")}
        turn = view["turn"]
        if kind == "dialog" and req.get("message","").endswith("选择 X 的值"):
            # The first entry is X=0, which kills unboosted X/X creatures.
            amounts = [int(k[7:]) for k in options if k.startswith("choice:") and k[7:].isdigit()]
            if amounts and max(amounts) > 0:
                return "choice:"+str(max(amounts))
            if "cancel" in options:
                return "cancel"
        if kind == "InputPassPriority":
            own = view["players"][0]
            if not view["stackCount"] and view["turnSeat"] == 1 and view["phase"] in ("MAIN1", "MAIN2"):
                for c in own["hand"]:
                    key = "card:"+str(c["id"])
                    if key in options and (turn,key) not in self.played:
                        self.played.add((turn,key))
                        return key
            if self.play_graveyard and not view["stackCount"]:
                for card in own.get("graveyardCards", []):
                    key = "card:"+str(card["id"])
                    if card["printingKey"] in self.watch and key in options and (turn,key) not in self.played:
                        self.played.add((turn,key))
                        return key
            # The default driver passes priority outside our main phases.
            # Opt in to exercise watched combat tricks in their legal windows.
            if self.play_responses and not view["stackCount"]:
                for card in own["hand"]:
                    key = "card:"+str(card["id"])
                    if card["printingKey"] in self.watch and key in options and (turn,key) not in self.played:
                        self.played.add((turn,key))
                        return key
            return "ok"
        if kind in ("InputAttack","InputBlock"):
            if kind=="InputBlock":
                # Provoke can force one particular blocker while the attacker
                # also forbids a second one. Keep the first legal assignment.
                if not self.block_attempts:
                    self.forced_block = "ok" not in options
                if self.forced_block and "ok" in options:
                    self.choices.clear()
                    self.block_attempts.clear()
                    self.forced_block = False
                    return "ok"
            for key in options:
                if key.startswith(("attack:","block:")):
                    group = (turn,kind,key.split(":")[1])
                    if group not in self.choices:
                        self.choices.add(group)
                        if kind == "InputBlock":
                            self.block_attempts.add(key)
                        return key
            if "ok" not in options:
                # If the declaration violates a blocking requirement, a
                # different attacker may be mandatory for this same blocker.
                if kind == "InputBlock":
                    for key, option in options.items():
                        if key.startswith("block:") and not option.get("selected") and key not in self.block_attempts:
                            self.block_attempts.add(key)
                            return key
                # A lone Mogg Flunkies or a single blocker against menace
                # must be withdrawn when no other creature can join it.
                undo = next((k for k in options if k.startswith(("block-remove:", "attack-remove:"))), None)
                if undo:
                    return undo
                raise AssertionError(("no legal combat declaration", kind, list(options)))
            # Extra combat phases can present these same creatures again.
            self.choices.clear()
            self.block_attempts.clear()
            return "ok"
        if kind == "InputSelectTargets":
            if "player:2" in options:
                return "player:2"
            for p in reversed(view["players"]):
                for c in p["battlefield"]:
                    key = "card:"+str(c["id"])
                    if key in options:
                        return key
        for key in ("keep","submit-order","confirm-cards","confirm-amount","ok","yes","player:2"):
            if key in options:
                return key
        for key, option in options.items():
            if key != "cancel" and not option.get("selected"):
                return key
        if "cancel" in options:
            return "cancel"
        raise AssertionError((kind,options))


def run(path, seeds, compare=None, watch=(), format_id="draft", play_responses=False, play_graveyard=False):
    pair = read_decks(path)
    expected = None
    if compare is not None:
        expected = iter(compare.read_text(encoding="utf-8-sig").splitlines())
    for seed in seeds:
        for order in (pair,pair[::-1]):
            driver = Driver(watch, play_responses, play_graveyard)
            _, (turn, winner) = duel(seed, 1, decks=order, format_id=format_id, choose=driver.choose,
                                      allow_lethal_draw=True)
            direction = "reversed" if order is not pair else "normal"
            line = f"{seed} {direction} {turn} {winner} {dict(driver.kinds)} {driver.trace.hexdigest()}"
            if watch:
                line += " " + json.dumps({k:sorted(v) for k,v in driver.observed.items()}, separators=(",",":"))
            print(line, flush=True)
            if expected is not None and next(expected, None) != line:
                raise ValueError(f"Missing or divergent replay: {path} {seed} {direction}")
    if expected is not None and next(expected, None) is not None:
        raise ValueError(f"Unmatched replays in {compare}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sample", type=Path)
    parser.add_argument("--seeds", nargs="+", type=int, default=[819])
    parser.add_argument("--compare", type=Path, help="Require the same seeds, results and decision traces as the reference log")
    parser.add_argument("--watch", nargs="+", default=[], help="Also compare which printing keys appeared on the stack or battlefield")
    parser.add_argument("--format", choices=["draft", "rochester", "sealed"], default="draft")
    parser.add_argument("--play-responses", action="store_true", help="Also play watched cards in other priority windows on an empty stack")
    parser.add_argument("--play-graveyard", action="store_true", help="Use enabled watched graveyard cards and report public graveyard casts separately")
    args = parser.parse_args()
    run(args.sample, args.seeds, args.compare, args.watch, args.format, args.play_responses, args.play_graveyard)
