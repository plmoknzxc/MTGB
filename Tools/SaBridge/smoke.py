"""Exercise the shipped worker over the same line protocol as the Unity battlefield."""
import json
import pathlib
import subprocess
import tempfile

WORKER = pathlib.Path(__file__).resolve().parents[2] / "Assets/StreamingAssets/SaRuntime/mtgb-sa.exe"
DECK = {"cards": [{"setCode": "M10", "collectorNumber": n, "count": c}
                  for n, c in [("246", 17), ("203", 10), ("172", 9), ("173", 4)]]}


def duel(seed, first, concede=False):
    facts = set()
    selected = set()
    mulligan = False
    stale_checked = False
    with tempfile.TemporaryDirectory() as temp:
        config = pathlib.Path(temp) / "start.json"
        config.write_text(json.dumps(dict(session="proof", seed=seed, startingLife=20,
                                          firstPlayerSeat=first, decks=[DECK, DECK])), encoding="utf-8")
        proc = subprocess.Popen([str(WORKER), str(config)], cwd=temp, text=True, encoding="utf-8",
                                stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        def send(kind, **fields):
            proc.stdin.write(json.dumps(dict(type=kind, session="proof", seat=1, **fields)) + "\n")
            proc.stdin.flush()
        def read():
            line = proc.stdout.readline()
            assert line, f"worker stopped: {proc.poll()}"
            return json.loads(line)
        try:
            for _ in range(4000):
                frame = read()
                for i, view in enumerate(frame["views"]):
                    assert view["seat"] == i + 1 and view["firstPlayerSeat"] == first
                    assert view["players"][1-i]["hand"] == []
                    assert len(view["players"][i]["hand"]) == view["players"][i]["handCount"]
                view = frame["views"][0]
                own, other = view["players"]
                if view["stackCount"]: facts.add("stack")
                if other["life"] < 20 or own["life"] < 20: facts.add("damage")
                if any(c["blocking"] for p in view["players"] for c in p["battlefield"]): facts.add("block")
                if frame["type"] == "ended":
                    assert frame["winnerSeat"] in (1, 2)
                    if concede: assert frame["winnerSeat"] == 2
                    send("shutdown")
                    assert proc.wait(timeout=5) == 0
                    return facts, (view["turn"], frame["winnerSeat"])
                req = frame["request"]
                assert req["seat"] == 1
                if not stale_checked:
                    send("respond", requestId=0, option="bogus")
                    assert read()["type"] == "rejected" and read() == frame
                    stale_checked = True
                choices = {c["id"]: c["label"] for c in req["options"]}
                if concede:
                    send("concede")
                    continue
                if "again" in choices and not mulligan:
                    opt = "again"
                    mulligan = True
                    facts.add("mulligan")
                elif "keep" in choices: opt = "keep"
                elif req["kind"] == "InputLondonMulligan":
                    assert req["selectedCount"] + req["remainingCount"] == 1
                    if req["remainingCount"]:
                        assert next(c for c in req["options"] if c["id"]=="ok")["disabled"]
                        send("respond", requestId=req["requestId"], option="ok")
                        assert read()["type"] == "rejected" and read() == frame
                        opt = next(k for k in choices if k.startswith("card:"))
                    elif "undo-bottom" not in facts:
                        opt = next(c["id"] for c in req["options"] if c.get("selected"))
                        facts.add("undo-bottom")
                    else:
                        opt = "ok"
                        facts.add("bottom")
                elif req["kind"] == "InputAttack":
                    members = [c["attackerId"] for c in req["options"] if c["id"].startswith("attack:")]
                    assigned = [c["attackerId"] for c in req["options"] if c["id"].startswith("attack-remove:")]
                    assert set(assigned)=={c["id"] for c in own["battlefield"] if c["attacking"]}
                    if assigned and "recall" not in facts:
                        opt = "reset-attacks"
                        facts.add("recall")
                    elif not assigned and len(members)>1 and "group" not in facts:
                        opt = next(k for k in choices if k.startswith("attack:"))
                        send("respond", requestId=req["requestId"], option=opt, order=[members[0],999999])
                        assert read()["type"] == "rejected" and read() == frame
                        send("respond", requestId=req["requestId"], option=opt, order=members)
                        assigned_frame=read()
                        changed=assigned_frame["request"]
                        assert changed["contextId"]==req["contextId"] and changed["requestId"]!=req["requestId"]
                        assert set(members)=={c["attackerId"] for c in changed["options"] if c["id"].startswith("attack-remove:")}
                        assert all(c["defenderId"]==other["targetId"] for c in assigned_frame["views"][0]["players"][0]["battlefield"] if c["attacking"])
                        send("respond", requestId=changed["requestId"], option="ok")
                        facts.add("group")
                        continue
                    else:
                        opt = "attack-all" if not assigned and members else "ok"
                elif req["kind"] == "InputPassPriority":
                    hand = {f"card:{c['id']}": c for c in own["hand"]}
                    playable = [k for k in choices if k in hand]
                    opt = next((k for k in playable if hand[k]["land"]), next(iter(playable), "ok"))
                    if opt in hand: facts.add("land" if hand[opt]["land"] else "cast")
                elif req["kind"] == "InputBlock":
                    opt = next((k for k in choices if k.startswith("block:") and k.split(":")[1] not in selected), "ok")
                    if opt.startswith("block:"): selected.add(opt.split(":")[1])
                    else: selected.clear()
                elif req["kind"]=="InputSelectCardsFromList":
                    cards=[c for c in req["options"] if c["id"].startswith("card:")]
                    assert all(c["card"]["id"]==int(c["id"].split(":")[1]) for c in cards)
                    opt="ok" if "ok" in choices else next(c["id"] for c in cards if not c["selected"])
                    facts.add("pick")
                elif req["kind"]=="AssignAmount":
                    assert req["allocations"] and req["maxCount"]==sum(x["amount"] for x in req["allocations"])
                    opt="confirm-amount"
                    facts.add("allocate")
                else:
                    raise AssertionError(req["kind"])
                send("respond", requestId=req["requestId"], option=opt)
            raise AssertionError("duel did not finish")
        finally:
            if proc.poll() is None: proc.kill()
            proc.wait()
            proc.stdin.close()
            proc.stdout.close()


if __name__ == "__main__":
    seen = set()
    for seed, first in [(812, 1), (712, 2), (900, 1)]:
        facts, result = duel(seed, first)
        print(seed, first, result, sorted(facts), flush=True)
        assert duel(seed, first) == (facts, result)
        seen.update(facts)
    assert {"mulligan","bottom","undo-bottom","recall","group","land","cast","stack","block","damage"} <= seen
    duel(42, 1, concede=True)
