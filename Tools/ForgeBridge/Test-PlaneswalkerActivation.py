"""A battlefield click must wait for a human's single planeswalker activation."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile

bridge = runpy.run_path(str(Path(__file__).with_name("Test-TableVariants.py")))
RT, Match = bridge["RT"], bridge["Match"]


def exercise(folder, name, loyalty, cost, confirm):
    puzzle = dict(title=name, goal="Survive", turns=4, attachments=[], state=[
        "turn=1", "activeplayer=human", "activephase=MAIN1",
        "humanlife=20", "ailife=20", "humanlibrary=Island;Island;Island",
        "ailibrary=Forest;Forest;Forest", f"humanbattlefield={name}|Counters:LOYALTY={loyalty};Mountain",
    ])
    start = dict(session="walker", formatId="none", seed=7, firstPlayerSeat=1,
                 startingLife=20, aiSeat=2, localPractice=True, decks=[{"cards": []}]*2,
                 localPuzzle=json.dumps(puzzle))
    if confirm:
        start["confirmPlaneswalkerActivation"] = True
    path = folder / "start.json"
    path.write_text(json.dumps(start), encoding="utf8")
    args = [str(RT/"jre/bin/java"), "-Djava.awt.headless=true", "-Dfile.encoding=UTF-8",
            "-Dmtgb.bridge.lazyCatalog=true", "-cp", os.pathsep.join(str(RT/p) for p in ("classes","lib/*")),
            "mtgb.bridge.ForgeBridge", str(RT/"assets"), str(path)]
    with subprocess.Popen(args, cwd=RT/"assets", env=dict(os.environ, APPDATA=str(folder), LOCALAPPDATA=str(folder)),
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                          text=True, encoding="utf8") as process:
        try:
            m = Match(process, "walker", folder)
            def permanent(who):
                return next(c for c in m.view["players"][0]["battlefield"] if c["name"]==who)
            walker = "card:" + str(permanent(name)["id"])
            m.pick("card:" + str(permanent("Mountain")["id"]))
            assert m.request["kind"] == "InputPassPriority" and permanent("Mountain")["tapped"]
            m.pick(walker)
            if confirm:
                assert m.request["message"] == "getAbilityToPlay" and m.ids == {"choice:0","cancel"}, m.ids
                assert m.request["sourceCardId"] == permanent(name)["id"]
                assert m.request["options"][0]["faceKind"] == "activation"
                assert permanent(name)["loyalty"] == loyalty and not m.view["stackCount"]
                m.pick("cancel")
                assert m.request["kind"] == "InputPassPriority" and walker in m.ids
                assert permanent(name)["loyalty"] == loyalty and not m.view["stackCount"]
                m.pick(walker)
                m.pick("choice:0")
            assert permanent(name)["loyalty"] == loyalty + cost and m.view["stackCount"] == 1
            m.until(lambda: m.view["stackCount"] == 0)
            assert walker not in m.ids
            if cost > 0:
                assert m.view["players"][1]["life"] == 18
            else:
                assert any(c.get("token") and c["power"] == 0 and c["toughness"] == 3
                           for c in m.view["players"][0]["battlefield"])
        finally:
            process.kill()
            process.wait()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        for case in [("Teyo, the Shieldmage", 5, -2, True), ("Chandra, Pyrogenius", 1, 2, True),
                     ("Teyo, the Shieldmage", 5, -2, False)]:
            exercise(Path(temp), *case)
            print("PASS", *case, flush=True)
