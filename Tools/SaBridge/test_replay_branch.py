"""Exercise SA replay handoff using real decision prefixes, without Unity.

Run from the project root with python -B Tools/SaBridge/test_replay_branch.py.
Optional --four-replay accepts the long-four-plane MTGBS1 fixture whose first
main phase starts at request 9. No saved replay is modified.
"""

import argparse
from contextlib import contextmanager
import gzip
import json
import os
from pathlib import Path
import subprocess
import tempfile
from threading import Timer


@contextmanager
def worker(exe, opening):
    with tempfile.TemporaryDirectory(prefix="sa-branch-") as folder:
        config = Path(folder, "start.json")
        config.write_text(json.dumps(opening), encoding="utf8")
        with subprocess.Popen(
            [exe, config], cwd=folder,
            env=dict(os.environ, APPDATA=folder, LOCALAPPDATA=folder),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            text=True, encoding="utf8", creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        ) as process:
            watchdog = Timer(45, process.kill)
            watchdog.start()
            try:
                yield process
            finally:
                watchdog.cancel()
                process.stdin.close()
                if process.poll() is None:
                    process.kill()


def receive(process, command=None, expected=("request", "branchEnd")):
    if command is not None:
        print(json.dumps(command), file=process.stdin, flush=True)
    line = process.stdout.readline()
    if not line:
        raise RuntimeError(process.stderr.read() or "worker exited before decision")
    msg = json.loads(line)
    assert msg["type"] in expected, msg.get("error")
    return msg


def response(msg, option=None, kind="respond"):
    request = msg.get("request", msg)
    return dict(type=kind, session=msg["session"], requestId=request["requestId"],
                seat=request.get("seat", 1), option=option)


def record_prefix(exe, seats, solo, off_turn=False, draft=False):
    team = seats == 4 and not draft
    deck = dict(cards=[dict(setCode="10E", collectorNumber="364", count=40 if draft else 60)])
    decks = [dict(deck, draftSetup=dict(seat=i + 1)) for i in range(seats)] if draft else [deck] * seats
    start = dict(session="takeover-draft" if draft else "takeover-test", seed=72,
                 formatId="draft" if draft else "none", decks=decks,
                 twoHeadedGiant=team, startingLife=30 if team else 20,
                 aiSeats=[2] if solo else [], aiSeat=2 if solo else 0, firstPlayerSeat=1)
    inputs = []
    with worker(exe, start) as proc:
        msg = receive(proc)
        for _ in range(80):
            req = msg["request"]
            view = msg["views"][0]
            option = "keep" if req["kind"] == "InputMulligan" else "ok"
            if view["phase"] == "MAIN1" and req["seat"] == 1:
                if not off_turn or view["turnSeat"] != 1:
                    return start, inputs, req["requestId"], board(msg)
                # Leave a real mana ability available on the opponent's turn.
                player = view["players"][0]
                if not player.get("battlefield"):
                    option = f"card:{player['hand'][0]['id']}"
            inputs.append(response(msg, option))
            msg = receive(proc, inputs[-1])
    raise AssertionError(f"main phase not reached (off_turn={off_turn})")


def board(msg):
    assert msg["request"]["seat"] == 1, "a non-controlled player asked for input"
    view = msg["views"][0]
    return (view["turn"], view["turnSeat"], view["phase"], [
        (p["life"], p["handCount"], p["libraryCount"],
         [c["id"] for c in p.get("hand") or []],
         [(c["id"], c["tapped"]) for c in p.get("battlefield") or []])
        for p in view["players"]
    ])


def exercise(exe, start, prefix, request_id, recorded, solo=False, off_turn=False):
    branch = dict(seat=1, requestId=request_id, inputs=prefix, solo=solo)
    with worker(exe, dict(start, replayBranch=branch)) as proc:
        msg = receive(proc)
        root = board(msg)
        opponent = 3 if start.get("twoHeadedGiant") else 2
        assert root[1:3] == (opponent if off_turn else 1, "MAIN1")
        assert msg["request"]["requestId"] == request_id and msg["branchDepth"] == 0
        assert recorded is None or root == recorded
        if off_turn:
            assert msg["request"]["kind"] == "InputPassPriority"
            land, tapped = root[3][0][4][0]
            assert not tapped
            # The active seat cannot answer a priority request for seat 1.
            wrong = dict(response(msg, f"card:{land}"), seat=opponent)
            rejected = receive(proc, wrong, expected=("rejected",))
            restored = receive(proc)
            assert rejected["error"] == "stale-request" and restored == msg
        else:
            land = root[3][0][3][0]
        for rewind in ("undo", "reset"):
            msg = receive(proc, response(msg, f"card:{land}"))
            player = board(msg)[3][0]
            if off_turn:
                assert player[4] == [(land, True)]
            else:
                # Moving to the battlefield creates a new SA object identifier.
                assert land not in player[3] and len(player[4]) == len(root[3][0][4]) + 1
            assert msg["views"][0]["players"][0]["battlefield"][-1]["name"] == "Plains"
            assert msg["branchDepth"] == 1
            before = msg["request"]["requestId"]
            msg = receive(proc, response(msg, kind=rewind))
            assert msg["request"]["requestId"] > before
            assert board(msg) == root and msg["branchDepth"] == 0
        # Undo and reset returned to the original hand. In free-for-all the
        # starting player drew on turn one and must get back down to seven.
        if not off_turn and root[3][0][1] > 7:
            msg = receive(proc, response(msg, f"card:{land}"))
        reached_second_main = False
        for _ in range(80):
            msg = receive(proc, response(msg, "ok"))
            if msg["type"] == "branchEnd":
                assert not solo and msg["error"] == "turn" and reached_second_main
                break
            state = board(msg)
            if state[2] == "MAIN2":
                reached_second_main = True
            if solo and state[0] > root[0] and state[1] == 1:
                break
            assert solo or state[:2] == root[:2]
        else:
            raise AssertionError("turn did not advance")
        msg = receive(proc, response(msg, kind="reset"))
        assert board(msg) == root and msg["branchDepth"] == 0
    print(f"PASS {start['session']} seats={len(start['decks'])} solo={solo} "
          f"turnSeat={root[1]} request={request_id}")


def reject_branch(exe, start, branch, expected="录像接管起点不符"):
    with worker(exe, dict(start, replayBranch=branch)) as proc:
        output, error = proc.communicate(timeout=15)
        assert proc.returncode and not output and expected in error, (
            branch["seat"], branch["requestId"], error or "unexpected acceptance")


def reject_other_seat(exe, start, prefix, request_id, solo):
    other = 3 if start.get("twoHeadedGiant") else 2
    branch = dict(seat=other, requestId=request_id, inputs=prefix, solo=solo)
    reject_branch(exe, start, branch, "无效的录像接管席位" if solo else "录像接管起点不符")
    print(f"PASS rejected {'AI' if solo else 'non-acting human'} takeover seat={other}")


def exercise_block(exe):
    # Both seats cast a Memnite, then only seat 2 attacks. The defender
    # takes over directly at the declaration, without an earlier priority stop.
    deck = dict(cards=[dict(setCode="SOM", collectorNumber="174", count=60)])
    start = dict(session="offturn-combat", seed=72, formatId="none", decks=[deck, deck],
                 aiSeat=0, aiSeats=[], firstPlayerSeat=1, startingLife=20)
    prefix = []
    cast = set()
    with worker(exe, start) as proc:
        msg = receive(proc)
        for _ in range(105):
            req = msg["request"]
            seat = req["seat"]
            view = msg["views"][seat - 1]
            if req["kind"] == "InputBlock":
                break
            option = "keep" if req["kind"] == "InputMulligan" else "ok"
            if (req["kind"] == "InputPassPriority" and view["phase"] == "MAIN1"
                    and view["turnSeat"] == seat and seat not in cast):
                option = f"card:{view['players'][seat - 1]['hand'][0]['id']}"
                cast.add(seat)
            if (req["kind"] == "InputAttack" and seat == 2
                    and not any(o["id"] == "reset-attacks" for o in req["options"])):
                option = "attack-all"
            prefix.append(response(msg, option))
            msg = receive(proc, prefix[-1])
        else:
            raise AssertionError("expected a block decision")
    assert seat == 1 and view["turnSeat"] == 2
    branch = dict(seat=seat, requestId=req["requestId"], inputs=prefix, solo=False)
    with worker(exe, dict(start, replayBranch=branch)) as proc:
        root = receive(proc)
        assert root["request"] == req and root["views"] == msg["views"]
        block = next(o["id"] for o in req["options"] if o["id"].startswith("block:"))
        linked = receive(proc, response(root, block))
        assert any(o["id"] == block and o["selected"] for o in linked["request"]["options"])
        after = receive(proc, response(linked, "ok"))
        assert after["request"]["kind"] == "InputPassPriority" and board(after)[1] == 2
        reset = receive(proc, response(after, kind="reset"))
        assert reset["request"]["options"] == req["options"] and reset["branchDepth"] == 0
    print("PASS defender took over at InputBlock, assigned and confirmed a block, then reset")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--worker", type=Path, default=Path("Assets/StreamingAssets/SaRuntime/mtgb-sa.exe"))
    cli.add_argument("--four-replay", type=Path)
    args = cli.parse_args()
    exe = args.worker.resolve()
    for count, solo, draft in ((2, False, False), (4, False, False), (2, True, False),
                               (3, False, True), (4, False, True), (5, False, True)):
        for off_turn in (False, True):
            args_for_game = record_prefix(exe, count, solo, off_turn, draft)
            exercise(exe, *args_for_game, solo=solo, off_turn=off_turn)
            reject_other_seat(exe, *args_for_game[:3], solo)
            if count == 2 and not solo and not off_turn:
                start, prefix, request_id, _ = args_for_game
                assert prefix[0]["option"] == "keep" and prefix[0]["seat"] == 1
                reject_branch(exe, start, dict(seat=1, requestId=prefix[0]["requestId"],
                                               inputs=[], solo=False))
                reject_branch(exe, start, dict(seat=1, requestId=request_id,
                                               inputs=prefix + [prefix[-1]], solo=False))
                print("PASS rejected mulligan and unconsumed prefix")
    exercise_block(exe)
    if args.four_replay:
        raw = args.four_replay.read_bytes()
        assert raw.startswith(b"MTGBS1\n")
        actions = json.loads(gzip.decompress(raw[7:]))["actions"]
        assert actions["opening"]["session"] == "long-four-plane"
        prefix = [step["input"] for step in actions["steps"] if "input" in step][:8]
        exercise(exe, actions["opening"], prefix, 9, None)
        assert args.four_replay.read_bytes() == raw


if __name__ == "__main__":
    main()
