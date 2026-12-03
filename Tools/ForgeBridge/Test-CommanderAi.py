"""Check who receives input when human and native AI seats share a Commander table."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile

fixture = runpy.run_path(str(Path(__file__).with_name("Test-FourCombatRestrictions.py")))
runtime = fixture["RT"]


def run(folder, bots, loki=0, giant=False):
    config = dict(session="commander-ai", formatId="commander", seed=7, startingLife=40,
                  firstPlayerSeat=loki or 1, commanderEvent="god-of-mischief" if loki else "",
                  aiSeats=bots, decks=[fixture["DECK"]] * 4, planechase=giant, twoHeadedGiant=giant)
    start = folder / "start.json"
    start.write_text(json.dumps(config), encoding="utf8")
    args = [str(runtime / "jre/bin/java"), "-Xmx720m", "-XX:ActiveProcessorCount=4",
            "-Dmtgb.bridge.lazyCatalog=true", "-Djava.awt.headless=true", "-Dfile.encoding=UTF-8",
            "-cp", os.pathsep.join(map(str, [runtime / "classes", runtime / "lib/*"])),
            "mtgb.bridge.ForgeBridge", str(runtime / "assets"), str(start)]
    with subprocess.Popen(args, cwd=runtime / "assets", text=True, encoding="utf8",
                          env=dict(os.environ, APPDATA=str(folder), LOCALAPPDATA=str(folder)),
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        try:
            game = fixture["Match"](proc, config["session"], folder)
            asked, played = set(), set()
            for _ in range(320):
                asked.add(game.request["seat"])
                assert not asked.intersection(bots) and len(game.views) == 4
                played.update(p["seat"] for p in game.view["players"] if p.get("battlefield"))
                if game.view["turn"] >= 5 and set(bots) <= played:
                    assert asked == set(range(1, 5)) - set(bots)
                    return
                options = [o["id"] for o in game.request["options"] if not o.get("disabled")]
                preferred = ["keep", "ok", "confirm-cards", "confirm-amount", "select:1"]
                game.pick(next((o for o in preferred if o in options), options[0]))
            raise AssertionError((game.view["turn"], game.request["kind"], asked, played))
        finally:
            proc.kill()


if __name__ == "__main__":
    for bots, loki, giant in [([2, 3, 4], 0, False), ([1, 3], 0, False),
                              ([2, 3, 4], 2, False), ([2, 3, 4], 1, False), ([2, 3, 4], 0, True)]:
        with tempfile.TemporaryDirectory() as directory:
            run(Path(directory), bots, loki, giant)
        print("PASS", bots, "Loki", loki, "Giant + Planechase", giant, flush=True)
