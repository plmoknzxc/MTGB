"""Cast Pithing Needle in SA, then exercise the chosen permanent's actual actions."""
import json
import pathlib
import re
from functools import lru_cache
import subprocess
import tempfile
from collections import Counter

from smoke import DECK, WORKER


@lru_cache(maxsize=1)
def translated_names():
    # Check display-name coverage only. Keys sent to SA remain canonical.
    root = pathlib.Path(__file__).resolve().parents[2] / "Assets/StreamingAssets/CardTranslations"
    han = re.compile(r"[\u3400-\u9fff]")
    found = set()
    for suffix in ("", ".supplement", ".arena", ".notes", ".printed", ".gatherer",
                   ".gatherer-prints", ".whisper", ".remaining-reviewed", ".review", ".rogue"):
        path = root / f"zh-CN{suffix}.txt"
        if not path.is_file():
            continue
        with path.open(encoding="utf-8-sig") as rows:
            for line in rows:
                fields = line.split("|", 3)
                if len(fields) == 4 and han.search(fields[1]):
                    found.add(fields[0])
    return found


def run(named):
    cards = [{"setCode": "M10", "collectorNumber": n, "count": count}
             for n, count in [("234", 14), ("217", 8), ("61", 8)]]
    with tempfile.TemporaryDirectory() as directory:
        config = pathlib.Path(directory) / "start.json"
        config.write_text(json.dumps(dict(session="needle", seed=812, startingLife=20,
                                          firstPlayerSeat=1, decks=[{"cards": cards}, DECK])), encoding="utf-8")
        with subprocess.Popen([WORKER, config], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              text=True, encoding="utf-8") as proc:
            triggered = mana_used = saw_loot_ability = False
            hand_before_loot = discarded = graveyard_before = None
            try:
                for _ in range(500):
                    raw = proc.stdout.readline()
                    assert raw, f"worker exited {proc.poll()}"
                    frame = json.loads(raw)
                    assert frame["type"] == "request", frame["type"]
                    request = frame["request"]
                    view = frame["views"][0]
                    own, foe = view["players"]
                    assert not foe["hand"] and not frame["views"][1]["players"][0]["hand"]
                    opts = {o["id"]: o for o in request["options"]}
                    kind = request["kind"]
                    hand = {c["name"]: "card:"+str(c["id"]) for c in own["hand"]}
                    field = own["battlefield"]
                    looter = next((c for c in field if c["name"] == "Merfolk Looter"), None)
                    lands = [c for c in field if c["land"] and not c["tapped"]]
                    pick = "ok"
                    if kind == "InputMulligan":
                        pick = "keep"
                    elif request.get("selectionPurpose") == "cardName":
                        names = {o["cardName"]: k for k, o in opts.items()}
                        assert not triggered and len(names) > 30000
                        missing = sorted(names.keys() - translated_names())
                        assert not missing, f"选牌名缺少中文译名，共 {len(missing)} 个，前 30 个为 {missing[:30]}"
                        assert all(n in names for n in ("Lightning Bolt", "Fire", "Ice", "Island"))
                        proc.stdin.write(json.dumps(dict(type="respond", session="needle", seat=1,
                            requestId=request["requestId"], option="choice:invented"))+"\n")
                        proc.stdin.flush()
                        assert json.loads(proc.stdout.readline())["type"] == "rejected"
                        assert json.loads(proc.stdout.readline()) == frame
                        pick = names[named]
                        triggered = True
                    elif kind == "InputPassPriority":
                        needle = next((c for c in field if c["name"] == "Pithing Needle"), None)
                        if needle:
                            assert needle["namedCards"] == [named] and triggered
                            other = next(c for c in frame["views"][1]["players"][0]["battlefield"] if c["id"] == needle["id"])
                            assert other["namedCards"] == [named]
                            if discarded is not None:
                                assert saw_loot_ability and own["handCount"] == hand_before_loot
                                assert Counter(c["name"] for c in own["graveyardCards"]) == graveyard_before + Counter([discarded])
                                break
                            if any(s["kind"] == "ability" and s["source"]["name"] == "Merfolk Looter"
                                   and s["description"] == "抓一张牌，然后弃一张牌。"
                                   for s in view["stackItems"]):
                                saw_loot_ability = True
                            if view["turnSeat"] == 1 and looter and not looter["summoningSick"] and not looter["tapped"]:
                                activate = "card:"+str(looter["id"])
                                assert (activate in opts) == (named != "Merfolk Looter")
                                if not mana_used and lands:
                                    pick = "card:"+str(lands[0]["id"])
                                    assert pick in opts
                                    mana_used = True
                                elif mana_used and sum(own["manaPool"]) > 0:
                                    if named == "Merfolk Looter":
                                        break
                                    pick = activate
                                    hand_before_loot = own["handCount"]
                                    graveyard_before = Counter(c["name"] for c in own["graveyardCards"])
                        elif looter and not looter["summoningSick"] and hand.get("Pithing Needle") in opts:
                            pick = hand["Pithing Needle"]
                        elif not looter and hand.get("Merfolk Looter") in opts:
                            pick = hand["Merfolk Looter"]
                        elif hand.get("Island") in opts:
                            pick = hand["Island"]
                    elif kind == "InputSelectCardsFromList":
                        pick = "ok" if "ok" in opts else next(k for k in opts if k.startswith("card:"))
                        if hand_before_loot is not None and view["phase"] != "CLEANUP":
                            assert saw_loot_ability and looter["tapped"]
                            assert own["handCount"] == hand_before_loot + 1
                            if pick != "ok":
                                discarded = opts[pick]["card"]["name"]
                    elif kind in ("InputAttack", "InputBlock"):
                        pass
                    else:
                        raise AssertionError((kind, request["message"]))
                    assert pick in opts, (kind, pick, list(opts)[:10])
                    proc.stdin.write(json.dumps(dict(type="respond", session="needle", seat=1, requestId=request["requestId"], option=pick))+"\n")
                    proc.stdin.flush()
                else:
                    raise AssertionError("did not complete the naming scenario")
                assert triggered and mana_used and (discarded is not None or named == "Merfolk Looter")
            finally:
                if proc.poll() is None:
                    proc.stdin.write('{"type":"shutdown","session":"needle"}\n')
                    proc.stdin.flush()
                    proc.wait(timeout=5)


if __name__ == "__main__":
    for name in ["Merfolk Looter", "Island", "Lightning Bolt", "Treetop Recluse"]:
        run(name)
        print("PASS", name, flush=True)
