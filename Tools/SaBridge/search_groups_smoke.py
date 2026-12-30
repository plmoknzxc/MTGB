"""Exercise autonomous casts and human group choices over the SA wire protocol."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from land_smoke import Table, WORKER


# One potential duplicate spans two zones. Another shares a mana value with
# the lands. Keep both here even though a hand-picked legal subset works.
MIXED = ["ZNR/384", "STH/98", "PLST/M15-197", "TD2/2", "ZNR/383"]
DISTINCT = ["STH/98", "W16/10"]
DRAKE = "TPR/81"
LIBRARY = ["STH/98", "ZNR/384", "ZNR/380", "PLST/M15-197", DRAKE,
           "ZNR/382", "ZNR/381", "ZNR/384", "ZNR/383", "TD2/2"]


def fixture(key, yard, manual):
    rows = [dict(printing="ZNR/384", zone="battlefield", seat=2, count=9, firstId=1, entry=1),
            dict(printing=key, zone="hand", seat=2, count=1)]
    for zone, keys in [("graveyard", yard), ("library", LIBRARY)]:
        rows.extend(dict(printing=k, zone=zone, seat=2, count=1) for k in keys)
    if key == "2X2/347":
        rows[0]["printing"] = "ZNR/381"
    if key == "DMU/185":
        rows.extend(dict(printing=k, zone="library", seat=2, count=1)
                    for k in ["A25/220", "2X2/267", "C15/220"])
    if key == "MUL/118":
        # Ten cards, four distinct colour pairs, several different names in
        # each of three pairs and a second copy of the same printing.
        rows = [rows[1]] + [dict(printing=f"ZNR/{380+i}", zone="battlefield", seat=2,
                                 count=1, firstId=i+1, entry=1) for i in range(5)]
        rows.extend(dict(printing=k, zone="library", seat=2, count=1)
                    for k in ["A25/220", "2X2/243", "2X2/267", "A25/199", "CMD/197",
                              "2X2/284", "C15/220", "C15/220", "ZNR/380", "ZNR/382"])
    rows.append(dict(printing="ZNR/381", zone="library", seat=1, count=10))
    return dict(session="mana", firstPlayerSeat=2, seed=11431, startingLife=20, formatId="none",
                aiSeats=[] if manual else [2], decks=[dict(cards=[]), dict(cards=[])],
                puzzle=dict(turns=3, phase="MAIN1", firstPlayer=2, life=[25, 25],
                            survive=False, rows=rows, goal=None))


def human_pick(t, name):
    assert t.seat == 2 and t.request["kind"] == "InputSelectCardsFromList"
    options = {o["id"]: o["card"]["name"] for o in t.request["options"] if "card" in o}
    if name == "Ecological Appreciation":
        conflict = [i for i, n in options.items() if n == "Runeclaw Bear"]
        rest = ["Wind Drake", "Memnite"]
    else:
        conflict = [i for i, n in options.items() if n in {"Forest", "Mountain", "Memnite"}]
        rest = ["Shock", "Runeclaw Bear"]
    first, second = conflict[:2]
    t.choose(first)
    assert first in t.options and set(conflict[1:]).isdisjoint(t.options)
    t.choose(second, reject=True)
    t.choose(first)
    assert set(conflict) <= t.options.keys()
    t.choose(second)
    for n in rest:
        t.choose(next(i for i in t.options if options.get(i) == n))
    t.choose("confirm-cards")


def check(t, name, yard, manual):
    if manual:
        t.choose("card:" + str(t.frame["views"][1]["players"][1]["hand"][0]["id"]))
        if name == "Ecological Appreciation":
            t.choose(next(k for k, v in t.options.items() if v == "X = 3"))
            t.choose("ok")
        t.choose("ok")
    spell, = t.view["stackItems"]
    assert spell["controllerSeat"] == 2 and spell["source"]["name"] == name
    t.choose("ok")
    if manual:
        human_pick(t, name)
    if name == "Niv-Mizzet Reborn":
        t.choose("ok")
        taken = {c["name"] for c in t.frame["views"][1]["players"][1]["hand"]}
        pairs = [{"Watchwolf", "Qasali Pridemage"}, {"Lightning Helix", "Boros Charm"},
                 {"Electrolyze", "Goblin Electromancer"}, {"Terminate"}]
        assert len(taken) == 4 and all(len(taken & pair) == 1 for pair in pairs), taken
    elif name != "Seasons Past":
        if t.request["kind"] == "RevealCards":
            t.choose("confirm-cards")
        assert t.seat == 1 and t.request["kind"] == "InputSelectCardsFromList"
        assert t.request["minCount"] == t.request["maxCount"] == 2
        options = t.request["options"]
        names = [o["card"]["name"] for o in options]
        if name == "Threats Undetected":
            power = {"Memnite": 1, "Watchwolf": 3, "Wind Drake": 2, "Runeclaw Bear": 2,
                     "Qasali Pridemage": 2, "Goblin Electromancer": 2}
            assert len(names) == 3 and {power[n] for n in names} == {1, 2, 3}, names
        else:
            count = 3 if name == "Ecological Appreciation" and yard == MIXED else 4
            assert len(names) == len(set(names)) == count, names
        for option in options[:2]:
            t.choose(option["id"])
        t.choose("confirm-cards")
        if name == "Ecological Appreciation":
            assert all(n in [c["name"] for c in t.opp["battlefield"]] for n in names[2:])
    else:
        # The AI can immediately cast one of the recovered cards. Inspect
        # what stayed behind in its graveyard, not just the current hand.
        left = t.opp["graveyard"]
        assert len(left) == len(yard) - 3 and set(left) <= {"Mountain", "Forest", "Memnite"}, left
    for _ in range(12):
        if t.view["stackCount"] == 0:
            return
        t.choose("ok")
    raise AssertionError("unresolved stack")


def run(worker, out):
    out.mkdir(parents=True, exist_ok=True)
    digest = hashlib.sha256(worker.read_bytes()).hexdigest()
    cases = [
        ("Ecological Appreciation", "STX/317", MIXED, False),
        ("Ecological Appreciation", "STX/317", DISTINCT, False),
        ("Ecological Appreciation", "STX/317", DISTINCT + [DRAKE], False),
        ("Seasons Past", "SOI/226", MIXED, False),
        ("Seasons Past", "SOI/226", DISTINCT + [DRAKE], False),
        ("Ecological Appreciation", "STX/317", MIXED, True),
        ("Seasons Past", "SOI/226", MIXED, True),
        ("Niv-Mizzet Reborn", "MUL/118", [], False),
        ("Threats Undetected", "DMU/185", [], False),
        ("Gifts Ungiven", "2X2/347", [], False),
    ]
    for i, (name, key, yard, manual) in enumerate(cases):
        config = out / f"search-{i}.json"
        config.write_text(json.dumps(fixture(key, yard, manual)), encoding="utf8")
        with (out / f"search-{i}.jsonl").open("w", encoding="utf8") as log:
            class Record(Table):
                def read(self):
                    super().read()
                    print(json.dumps(self.frame, ensure_ascii=False), file=log)
            with subprocess.Popen([worker, config], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  text=True, encoding="utf8") as proc:
                try:
                    check(Record(proc, 1), name, yard, manual)
                finally:
                    proc.stdin.close()
                    if proc.wait(timeout=10) != 0:
                        raise RuntimeError(f"{name} exited {proc.returncode}")
        print(i, name, "manual" if manual else "AI", "ok")
    print("Verified", len(cases), "group choices", digest)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--worker", type=Path, default=WORKER)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as temp:
        run(args.worker.resolve(), args.out or Path(temp))
