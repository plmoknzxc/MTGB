"""Private observation stream, saved order and authority-selected deck limits."""
from collections import Counter
import json
import subprocess
import tempfile
from pathlib import Path

from land_smoke import WORKER, deck
from saved_order_smoke import scenario


def opening(decks, *, options=None, **settings):
    return dict(session="table-test", formatId="none", seed=819, startingLife=20,
                firstPlayerSeat=1, aiSeat=0, aiSeats=[], decks=decks, sessionOptions=options or {}) | settings


def exercise(config, *, play=False, reject=False):
    frames, observations = [], []
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "start.json"
        path.write_text(json.dumps(config), encoding="utf8")
        with subprocess.Popen([WORKER, path], cwd=tmp, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf8") as proc:
            again = False
            try:
                for _ in range(500):
                    line = proc.stdout.readline()
                    if not line:
                        break
                    if line.startswith("@audit "):
                        payload = line[7:].strip()
                        observations.append(json.loads(payload) if payload.startswith("{") else payload)
                        continue
                    frame = json.loads(line)
                    assert "auditLibrary" not in line and "libraryAudit" not in line and "shuffle_before" not in line
                    if "views" not in frame:
                        if reject and frame.get("type") == "fatal":
                            break
                        raise AssertionError(str(frame)[:240])
                    frames.append(frame)
                    if not play or frame["type"] == "ended" or frame["views"][0]["turn"] >= 3:
                        break
                    req = frame["request"]
                    options = [o["id"] for o in req["options"] if not o.get("disabled") and not o.get("selected")]
                    if "again" in options and not again:
                        again = True
                        choice = "again"
                    else:
                        choice = next((key for key in ("keep","ok","confirm","yes") if key in options), None)
                        if not choice:
                            choice = options[0]
                    proc.stdin.write(json.dumps(dict(type="respond",session=config["session"],seat=req["seat"],
                                                    requestId=req["requestId"],option=choice)) + "\n")
                    proc.stdin.flush()
                else:
                    raise AssertionError("Progress stopped")
            finally:
                proc.stdin.close()
                proc.wait(timeout=10)
            error = proc.stderr.read()
            if reject:
                assert not frames and not observations and "panicked" not in error, (error, len(frames))
            else:
                assert proc.returncode == 0 and frames, (proc.returncode, error[:800])
    return frames, observations


def audit():
    for saved in (False, True):
        decks, _ = scenario()
        config = opening(decks, noShuffle=saved, options={"physicalShuffle": True})
        plain, private = exercise(config, play=True)
        assert not private and plain[-1]["views"][0]["turn"] >= 3
        config["sessionOptions"]["auditLibrary"] = True
        frames, private = exercise(config, play=True)
        assert plain == frames and private[0] == "ready", "Observer affected the game"
        pairs, seen, totals = {}, {}, Counter()
        for i, event in enumerate(private[1:], 2):
            assert event["seq"] == i
            for card in event.get("identities", []):
                assert card["id"] not in seen and card["printing"]
                seen[card["id"]] = card
            ids = event["library"]
            assert len(ids) == len(set(ids)) and set(ids) <= seen.keys()
            if "beforeSeq" not in event:
                pairs[i] = event
                continue
            before = pairs.pop(event["beforeSeq"])
            assert event["seat"] == before["seat"] and before["type"].replace("_before", "_after") == event["type"]
            totals[event["type"]] += 1
            if event["type"] == "shuffle_after":
                assert sorted(ids) == sorted(before["library"])
                assert (ids == before["library"]) == saved
            else:
                assert [card["id"] for card in event["drawn"]] == [before["expectedId"]]
                assert ids == before["library"][1:]
        assert not pairs and totals["shuffle_after"] >= 3 and totals["draw_after"] >= 22, totals
        print("saved" if saved else "physical", len(frames), dict(totals), "observer-neutral")


def boundaries():
    normal = deck({"10E/364": 60})
    def make(n, reserve=0):
        d = deck({"10E/364": n}) if n else dict(cards=[])
        if reserve:
            d["sideboard"] = deck({"10E/365": reserve})["cards"]
        return d
    for n, side, options, reject in (
        (500, 0, {}, False), (470, 30, {"maximumSideboardSize": 30}, False),
        (471, 30, {"maximumSideboardSize": 30}, True),
        (60, 16, {}, True), (60, 16, {"maximumSideboardSize": 15}, True),
        (60, 30, {"skipDeckCheck": True}, False), (501, 0, {"skipDeckCheck": True}, True),
        (6, 0, {}, True), (6, 0, {"minimumMainDeckSize": 6}, False),
        (1, 0, {"skipDeckCheck": True}, False), (0, 0, {"skipDeckCheck": True}, False)):
        exercise(opening([make(n,side),normal], options=options), reject=reject)
    for fmt, life in (("commander",40),("brawl",25),("duelcommander",20)):
        count = 4 if fmt == "commander" else 2
        cfg = opening([normal]*count, formatId=fmt, startingLife=life)
        exercise(cfg, reject=True)
        cfg["sessionOptions"] = dict(skipDeckCheck=True)
        exercise(cfg)
    print("PASS host deck limits; strict mode, practice, Commander and aggregate cap")


if __name__ == "__main__":
    audit()
    boundaries()
