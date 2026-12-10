"""Drive Omniscience Draft through the same requests as a two-player client."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile

bridge = runpy.run_path(str(Path(__file__).with_name("Test-TableVariants.py")))
RT, Match, default = (bridge[key] for key in ("RT", "Match", "pick_default"))
EMBLEM = "全知全能徽记"


def main(folder, omni):
    mode = "omniscience-draft" if omni else "draft"
    deck = {"cards": [{"setCode": "10E", "collectorNumber": "268", "count": 40}]}
    start = folder / "start.json"
    start.write_text(json.dumps(dict(session=mode, formatId=mode, startingLife=20, seed=7,
                                    firstPlayerSeat=1, allowDraftEmblemManaUndo=True, decks=[deck, deck])), encoding="utf8")
    cp = os.pathsep.join(str(RT / part) for part in ("classes", "lib/*"))
    args = [str(RT / "jre/bin/java"), "-Xmx640m", "-Djava.awt.headless=true",
            "-Dmtgb.bridge.lazyCatalog=true", "-Dfile.encoding=UTF-8", "-cp", cp,
            "mtgb.bridge.ForgeBridge", str(RT / "assets"), str(start)]
    with subprocess.Popen(args, cwd=RT / "assets", env=dict(os.environ, APPDATA=str(folder), LOCALAPPDATA=str(folder)),
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                          text=True, encoding="utf8") as process:
        try:
            m = Match(process, mode, folder)
            if omni:
                m.until(lambda: "Mulligan" in m.request["kind"])
                assert [p["handCount"] for p in m.view["players"]] == [3, 3]
                m.pick("cancel")
                m.until(lambda: m.request["kind"] == "InputLondonMulligan")
                assert m.request["remainingCount"] == 1
                hand = m.view["players"][0]["hand"]
                assert len(hand) == 3
                m.pick("card:" + str(hand[0]["id"]))
            m.until(lambda: m.request["kind"] == "InputPassPriority" and m.view["phase"] == "MAIN1")
            assert [p["handCount"] for p in m.view["players"]] == ([2, 3] if omni else [7, 7])
            bears = m.view["players"][0]["hand"][0]
            cast = "card:" + str(bears["id"])
            if not omni:
                assert cast not in m.ids and not any(p["emblems"] for p in m.view["players"])
                return
            ids = ["card:" + str(next(e["id"] for e in p["emblems"] if e["name"] == EMBLEM))
                   for p in m.view["players"]]
            assert ids[0] in {"card:" + str(c["id"]) for c in m.view["playableCommand"]}
            assert cast in m.ids and ids[0] in m.ids and ids[1] not in m.ids, (m.ids, ids)
            m.pick(cast)
            for _ in range(16):
                if m.view["players"][0]["battlefield"]:
                    break
                if m.request["kind"] == "ChooseSpellAbility":
                    options = [o for o in m.request["options"] if not o.get("disabled")]
                    m.pick(next(o["id"] for o in options if "全知全能" in o["label"] or "without paying" in o["label"].lower()))
                else:
                    default(m)
            assert any(c["name"] == "Grizzly Bears" for c in m.view["players"][0]["battlefield"]), m.request
            activated = set()
            for _ in range(140):
                turn, seat = m.view["turn"], m.request["seat"]
                own, enemy = ids[seat-1], ids[2-seat]
                if m.request["kind"] == "InputPassPriority":
                    assert enemy not in m.ids
                    if seat != m.view["turnSeat"] or m.view["stackCount"]:
                        assert all("card:" + str(c["id"]) not in m.ids
                                   for c in m.view["players"][seat-1]["hand"])
                    if (turn, seat) in activated:
                        assert own not in m.ids, (turn, seat, m.ids)
                    elif own in m.ids:
                        before = m.view["players"][seat-1]["manaPool"]
                        m.pick(own)
                        after = m.view["players"][seat-1]["manaPool"]
                        assert [a-b for a,b in zip(after,before)] == [1,1,1,1,1,0], (before, after, m.request)
                        assert own not in m.ids and "undo-mana" in m.ids, m.request
                        m.pick("undo-mana")
                        assert m.view["players"][seat-1]["manaPool"] == before
                        assert own in m.ids and "undo-mana" not in m.ids
                        m.pick(own)
                        assert m.view["players"][seat-1]["manaPool"] == after
                        activated.add((turn,seat))
                        continue
                if activated >= {(1,1),(1,2),(2,1),(2,2)}:
                    return
                default(m)
            raise AssertionError(activated)
        finally:
            process.kill()
            process.wait()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        for omni in (False, True):
            main(Path(temp), omni)
            print("PASS", "Omniscience Draft" if omni else "ordinary draft", flush=True)
