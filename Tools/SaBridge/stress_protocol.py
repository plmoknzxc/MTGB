"""Play seeded starts through a packaged SA process. Store actions, never views.

Example: python -B Tools/SaBridge/stress_protocol.py --batch first --rounds 1
Pass --replay first to drive the same seat through saved selections on a new build.
"""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
from random import Random
import subprocess
from threading import Timer
import time

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT / ".tools/sa-validation/ai-stress"
WORKER = Path(os.getenv("MTGB_SA_WORKER", ROOT / "Assets/StreamingAssets/SaRuntime/mtgb-sa.exe")).resolve()


def require(ok, reason):
    if not ok:
        raise RuntimeError(reason)


def choose(req, view, history, rng):
    """The policy sees exactly one player's own seat projection and public actions."""
    seat, turn = req["seat"], view["turn"]
    own = view["players"][seat - 1]
    opts = {o["id"]: o for o in req["options"] if not o.get("disabled")}
    kind = req["kind"]
    tag = req["contextId"], kind
    history[tag] += 1
    free = [k for k, o in opts.items() if not o.get("selected")]
    if "keep" in opts:
        lands = sum(c["land"] for c in own["hand"])
        if "again" in opts and history["again"] < 2 and not 2 <= lands <= 5:
            history["again"] += 1
            return "again"
        return "keep"
    if "submit-order" in opts:
        return "submit-order"
    if kind == "InputPassPriority":
        playable = own["hand"] + own.get("commanders", [])
        for land in (True, False):
            ids = [f"card:{c['id']}" for c in playable if bool(c.get("land")) == land]
            ready = [k for k in ids if k in opts and history[turn, k] < 2]
            if ready:
                key = rng.choice(ready)
                history[turn, key] += 1
                return key
        die = f"card:{view.get('planarDieId')}"
        if die in opts and not history[turn, die]:
            history[turn, die] += 1
            return die
        if "ok" in opts:
            return "ok"
    if kind == "InputAttack":
        if "attack-all" in opts and history[tag] == 1:
            return "attack-all"
        used = {o.get("attackerId") for k, o in opts.items() if k.startswith("attack-remove:")}
        attacks = [k for k in free if k.startswith("attack:") and opts[k].get("attackerId") not in used]
        if attacks and history[tag] < 32:
            return rng.choice(attacks)
    if kind == "InputBlock":
        used = {o.get("defenderId") for o in opts.values() if o.get("selected")}
        blocks = [k for k in free if k.startswith("block:") and opts[k].get("defenderId") not in used]
        if blocks and history[tag] < 25 and not history[tag, "undo-blocks"]:
            return rng.choice(blocks)
        if "ok" not in opts:
            # A legal single block may no longer be legal once the group grows
            # (Silent Arbiter). Undo instead of toggling the same last blocker.
            undo = [k for k in opts if k.startswith("block-remove:")]
            if undo:
                history[tag, "undo-blocks"] += 1
                return undo[-1]
    for key in ("confirm-targets", "confirm-cards", "confirm-amount", "confirm-scry", "ok", "yes"):
        if key in opts:
            return key
    for prefix in ("player:", "choice:", "stack:", "card:", "scry-", ""):
        candidates = [k for k in free if k.startswith(prefix) and k not in ("cancel", "undo", f"player:{seat}")]
        if candidates:
            return rng.choice(candidates)
    require(opts, "no legal choices")
    return next(iter(opts))


def validate(frame, actor, count, giant, stats):
    ended = frame["type"] == "ended"
    views = frame["views"]
    require(len(views) == count, "projection count")
    if not ended:
        require(frame["request"]["seat"] == actor, "AI seat asked for input")
    for i, v in enumerate(views, 1):
        require(v["seat"] == i and len(v["players"]) == count, "seat ordering")
        require(v["prioritySeat"] == (0 if ended else actor), "priority")
        require(not v["canRespond"] or (i == actor and not ended), "nonactor can respond")
        if ended:
            require(v["winnerSeats"] == frame["winnerSeats"], "winner disagreement")
        for j, p in enumerate(v["players"], 1):
            require(p["seat"] == j, "player ordering")
            require(not p.get("reviewLibrary") or (ended and i == j), "private library leak")
            if i != j:
                require(not p.get("sideboardCards"), "sideboard exposed")
                if giant and (i - 1) // 2 == (j - 1) // 2:
                    require(p["hand"] == views[j-1]["players"][j-1]["hand"], "teammate hand mismatch")
                elif p.get("hand"):
                    # Some rules explicitly reveal hands, count such frames separately.
                    stats["visibleOtherHand"] += 1
            for field in ("life", "handCount", "libraryCount"):
                require(p[field] == views[0]["players"][j-1][field], "public field mismatch " + field)
    if ended:
        winners = frame["winnerSeats"]
        require(len(set(winners)) == len(winners) and set(winners) <= set(range(1, count+1)),
                "invalid winner seats")
        if giant:
            require(sorted(winners) in ([], [1, 2], [3, 4]), "invalid team winners")
    else:
        require(not views[actor-1]["players"][actor-1]["eliminated"], "eliminated actor")


def play(path, seconds, replay=None, *, observe=None):
    # The worker changes cwd to the individual case directory.
    path = path.resolve(strict=True)
    start = json.loads(path.read_bytes())
    seats = len(start["decks"])
    actor, = set(range(1, seats + 1)) - set(start["aiSeats"])
    rng = Random(start["seed"])
    stats, history = Counter(), Counter()
    began = time.monotonic()
    moves = []
    result = dict(status="failed", actor=actor, seed=start["seed"], seats=seats, moves=moves, stats=stats)
    proc = subprocess.Popen([WORKER, path], cwd=path.parent, stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    timer = Timer(seconds, proc.kill)
    timer.start()

    def send(cmd):
        proc.stdin.write((json.dumps(dict(cmd, session=start["session"])) + "\n").encode())
        proc.stdin.flush()

    def read():
        raw = proc.stdout.readline()
        require(raw, "worker timeout" if time.monotonic() - began >= seconds else "worker exited")
        return json.loads(raw)

    try:
        for step in range(3500):
            frame = read()
            require(frame.get("type") != "rejected", str(frame.get("error", "rejected")))
            validate(frame, actor, seats, start.get("twoHeadedGiant"), stats)
            view = frame["views"][actor - 1]
            if observe is not None:
                observe(step, frame.get("request"), view)
            result.update(turn=view["turn"], phase=view["phase"])
            if frame["type"] == "ended":
                require(not replay or step >= len(replay), "early replay termination")
                result.update(status="ended", winners=frame["winnerSeats"])
                break
            r = frame["request"]
            result.update(kind=r["kind"], lastSource=(r.get("sourceCard") or {}).get("name"))
            available = [o["id"] for o in r["options"] if not o.get("disabled")]
            key = choose(r, view, history, rng)
            cmd = dict(type="respond", requestId=r["requestId"], option=key, seat=actor)
            if key == "submit-order":
                cmd["order"] = [int(k.split(":")[1]) for k in available if k.startswith("order:")]
            if replay is not None and step < len(replay):
                require(replay[step]["requestId"] == r["requestId"], "replay request diverged")
                cmd = replay[step]
            require(cmd["option"] in available, "selection unavailable")
            if step in (0, 2) or (r["kind"] == "InputSelectTargets" and not stats["wrongTargetSeat"]):
                tag = {0: "wrongSeat", 2: "staleRequest"}.get(step, "wrongTargetSeat")
                invalid = dict(cmd, requestId=0) if step == 2 else dict(cmd, seat=actor % seats + 1)
                send(invalid)
                require(read()["type"] == "rejected" and read() == frame, "unauthorized request not rejected cleanly")
                stats[tag] += 1
            stats[r["kind"]] += 1
            moves.append(cmd)
            send(cmd)
        else:
            result["error"] = "step limit"
    except Exception as exc:
        result.update(error=str(exc)[:280])
    finally:
        timer.cancel()
        try:
            _, err = proc.communicate((json.dumps(dict(type="shutdown", session=start["session"])) + "\n").encode()
                                      if proc.poll() is None else None, timeout=3)
        except subprocess.TimeoutExpired:
            proc.kill()
            _, err = proc.communicate()
        if err:
            result["stderr"] = err.decode("utf8", "replace")[-540:]
        result.update(exit=proc.returncode, steps=len(moves), seconds=round(time.monotonic() - began, 2))
        if proc.returncode and result["status"] == "ended":
            result.update(status="failed", error="nonzero terminal exit")
    return result


def save(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False), encoding="utf8")


def run(source, out, seconds, previous):
    home = out / source.parent.name
    home.mkdir()
    start = json.loads(source.read_bytes())
    actor = start["firstPlayerSeat"]
    if source.parent.name.endswith("-0002"):
        actor = actor % len(start["decks"]) + 1
    start.pop("aiSeat", None)
    start["aiSeats"] = [i for i in range(1, len(start["decks"])+1) if i != actor]
    path = home / "start.json"
    save(path, start)
    old = None
    if previous:
        prev = previous / home.name
        require((prev / "start.json").read_bytes() == path.read_bytes(), "start changed")
        old = json.loads((prev / "game.json").read_bytes())["moves"]
    game = play(path, seconds, old)
    save(home / "game.json", game)
    brief = {k: v for k, v in game.items() if k != "moves"}
    if game["status"] != "ended":
        retry = play(path, seconds, game["moves"])
        save(home / "retry.json", retry)
        brief["reproduced"] = all(retry.get(k) == game.get(k) for k in
                                  ("status", "error", "steps", "kind", "phase", "turn", "stderr"))
    print(home.name, game["status"], game.get("error", ""), game.get("stderr", "")[:130],
          game["steps"], game["seconds"], flush=True)
    return home.name, brief


def main():
    ap = argparse.ArgumentParser()
    dest = ap.add_mutually_exclusive_group(required=True)
    dest.add_argument("--batch")
    dest.add_argument("--output", type=Path)
    ap.add_argument("--inputs", type=Path, nargs="+", help="self-play output directories")
    ap.add_argument("--rounds", type=int, default=1)
    ap.add_argument("--replay")
    ap.add_argument("--seconds", type=int, default=120)
    ap.add_argument("--only", nargs="*")
    opt = ap.parse_args()
    root = BASE / "protocol"
    out = opt.output or (root / opt.batch)
    previous = root / opt.replay if opt.replay else None
    inputs = opt.inputs or ([previous] if previous else
                           [BASE / tag for tag in ("multi-first", "constructed", "limited-first")])
    paths = [p for folder in inputs
             for p in sorted(folder.glob("*/start.json"))
             if (p.parent.name in opt.only if opt.only else int(p.parent.name.rsplit("-",1)[-1]) <= opt.rounds)]
    require(paths and (not opt.only or len(paths) == len(opt.only)), "missing input starts")
    require(len({p.parent.name for p in paths}) == len(paths), "duplicate case names")
    out.mkdir(parents=True)
    digest = sha256(WORKER.read_bytes()).hexdigest()
    index = WORKER.with_name("printings.tsv").read_bytes()
    header, data = index.split(b"\n", 1)
    require([s.lower() for s in header.decode().split("\t")[1:]] == [digest, sha256(data).hexdigest()],
            "worker/index mismatch")
    save(out / "manifest.json", dict(worker=digest, index=sha256(index).hexdigest(),
                                    driver=sha256(Path(__file__).read_bytes()).hexdigest(), inputs=[p.parent.name for p in paths]))
    with ThreadPoolExecutor(max_workers=2) as pool:
        results = dict(pool.map(lambda p: run(p, out, opt.seconds, previous), paths))
    save(out / "results.json", results)
    require(sha256(WORKER.read_bytes()).hexdigest() == digest, "worker changed during run")
    return int(any(s["status"] != "ended" for s in results.values()))


if __name__ == "__main__":
    raise SystemExit(main())
