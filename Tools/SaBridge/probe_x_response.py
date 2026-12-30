"""Drive an X counterspell response against a two-mana creature in a fresh worker.

This probe only examines option availability. It never authorizes a card.
"""
import json
import os
from pathlib import Path
import sys


def probe(wave, name):
    ext = wave / "extended"
    script = json.loads((wave / "raw.json").read_bytes())[name]
    cost = next(line[9:] for line in script.splitlines() if line.startswith("ManaCost:"))
    colors = cost.split()
    if colors.count("X") != 1 or not set(colors) <= set("XWUBRG"):
        raise ValueError(cost)
    colors.remove("X")
    colors.extend(["G", "G"])

    # land_smoke loads the normal printing table on import. Limit the
    # diagnostic mapping override to this one subprocess.
    os.environ["MTGB_SA_WORKER"] = str((wave.parent.parent / "sa-check-current" /
                                      wave.name.replace("wave", "worker") / "mtgb-sa.exe").resolve())
    import land_smoke
    from single166_checks import held, play, advance, LAND
    from pipeline_smoke import pay

    land_smoke.WORKER = (ext / "isolated.exe").resolve()
    land_smoke.KEYS.clear()
    for line in (ext / "diagnostic.tsv").read_text(encoding="utf8").splitlines():
        key, title = line.split("\t")
        land_smoke.KEYS[title] = key

    bear = "Runeclaw Bear"
    with land_smoke.table({LAND: 36, name: 24}, 1, life=80, opponent={"Forest": 30, bear: 30}) as t:
        for turn in range(1, 28):
            advance(t, name, lambda: t.view["turn"] == turn and t.view["phase"] == "MAIN1"
                    and t.request["kind"] == "InputPassPriority" and t.seat == 1 + (turn+1)%2
                    and not t.view["stackCount"])
            if turn % 2:
                if held(t, 1, LAND):
                    play(t, 1, LAND)
                continue
            if held(t, 2, "Forest"):
                play(t, 2, "Forest")
            if (len(t.opp["battlefield"]) < 2 or not held(t, 2, bear)
                    or not held(t, 1, name) or len(t.own["battlefield"]) < len(colors)):
                continue
            play(t, 2, bear)
            advance(t, name, lambda: t.seat == 1 and t.view["stackCount"] == 1)
            pay(t, colors)
            play(t, 1, name)
            assert t.request["kind"] == "dialog" and "choice:2" in t.options, t.options
            t.choose("choice:2")
            assert t.request["kind"] == "InputSelectTargets" and t.view["stackCount"] == 1
            print(json.dumps(sorted(t.options)))
            return
    raise ValueError("Did not reach the counterspell response window")


if __name__ == "__main__":
    probe(Path(sys.argv[1]), sys.argv[2])
