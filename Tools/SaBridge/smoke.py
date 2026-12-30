"""Exercise the shipped worker over the same line protocol as the Unity battlefield."""
import json
import os
import pathlib
import subprocess
import tempfile

WORKER = pathlib.Path(os.environ.get("MTGB_SA_WORKER",
    pathlib.Path(__file__).resolve().parents[2] / "Assets/StreamingAssets/SaRuntime/mtgb-sa.exe")).resolve()
DECK = {"cards": [{"setCode": "M10", "collectorNumber": n, "count": c}
                  for n, c in [("246", 17), ("203", 10), ("172", 9), ("173", 4)]]}


def validate_winner(frame, allow_lethal_draw):
    winner = frame["winnerSeat"]
    if winner == 0 and allow_lethal_draw:
        # No winner is valid only with positive evidence from both seats.
        assert len(frame["views"]) == 2
        life = []
        for view in frame["views"]:
            assert [p["seat"] for p in view["players"]] == [1, 2]
            assert all(p["eliminated"] and p["life"] <= 0 for p in view["players"])
            life.append([p["life"] for p in view["players"]])
        assert life[0] == life[1]
    else:
        assert winner in (1, 2)


def duel(seed, first, concede=False, decks=None, inspect=None, format_id="none", choose=None,
         allow_lethal_draw=False):
    facts = set()
    selected = set()
    mulligan = False
    stale_checked = False
    with tempfile.TemporaryDirectory() as temp:
        config = pathlib.Path(temp) / "start.json"
        config.write_text(json.dumps(dict(session="proof", seed=seed, startingLife=20, formatId=format_id,
                                          firstPlayerSeat=first, decks=decks or [DECK, DECK])), encoding="utf-8")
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
                if inspect:
                    inspect(frame)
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
                    validate_winner(frame, allow_lethal_draw)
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
                if choose is not None:
                    opt = choose(req, view)
                    assert any(c["id"] == opt and not c.get("disabled") for c in req["options"]), (req["kind"], opt)
                elif "again" in choices and not mulligan:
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
                elif req["kind"] == "dialog" and format_id == "omniscience-draft":
                    free, = [c for c in req["options"] if c.get("faceKind") == "alternative"
                             and c["label"] == "全知全能徽记 · 不支付法术力费用" and not c.get("disabled")]
                    assert any(c["id"] == req["sourceCardId"] for c in own["hand"])
                    opt = free["id"]
                    facts.add("emblem-cast")
                elif req["kind"] == "InputSelectTargets":
                    assert "player:2" in choices and req["sourceCard"]["name"] in (
                        "Shock", "Lightning Bolt", "Volcanic Hammer")
                    opt = "player:2"
                    facts.add("target")
                elif req["kind"] == "InputAttack":
                    assert not any(c["attacking"] for c in frame["views"][1]["players"][0]["battlefield"])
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
                        assert not any(c["attacking"] for c in assigned_frame["views"][1]["players"][0]["battlefield"])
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
                    assert not any(c["blocking"] for c in frame["views"][1]["players"][0]["battlefield"])
                    assert {c["id"] for c in other["battlefield"] if c["attacking"]} == {
                        c["id"] for c in frame["views"][1]["players"][1]["battlefield"] if c["attacking"]}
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
                if req["kind"] == "OrderAbilities" and opt == "submit-order":
                    order = [int(c["id"].split(":")[1]) for c in req["options"] if c["id"].startswith("order:")]
                    send("respond", requestId=req["requestId"], option=opt, order=order)
                else:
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
    # Match DeckRepository.CreateDefaultDeck (the built-in 60-card red Starter).
    starter = {"cards": [{"setCode": s, "collectorNumber": n, "count": count}
                         for s, n, count in [("10E", "376", 36), ("2ED", "162", 4),
                                             ("10E", "224", 4), ("10E", "232", 4),
                                             ("10E", "209", 4), ("7ED", "226", 4), ("10E", "212", 4)]]}
    for first in (1, 2):
        facts, outcome = duel(819, first, decks=[starter, starter])
        assert {"target", "damage", "cast", "stack"} <= facts
        print("PASS Starter", first, outcome)
