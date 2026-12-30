"""Public, authenticated SA requests only. No fixtures, scripted cards or engine hooks."""
from contextlib import contextmanager
from pathlib import Path
from collections import deque
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import threading

HERE = Path(__file__).resolve().parent
BRIDGE = HERE.parents[1]
sys.path.insert(0, str(BRIDGE))
from commander_smoke import Match, deck, key
from smoke import WORKER

CATALOG = BRIDGE / "variants" / "special.jsonl"
ROWS = [r for r in map(json.loads, CATALOG.read_text(encoding="utf8").splitlines()) if r["kind"] != "Host"]
INDEX = {k: r for r in ROWS for k in r["printings"]}
assert len(ROWS) == 474 and len(INDEX) == sum(len(r["printings"]) for r in ROWS) == 681
HAN = re.compile(r"[\u3400-\u9fff]")
assert all(r["zh"].strip() for r in ROWS)
NAMES = {r["name"]: r for r in ROWS}
KEYS = {}


def sha(path):
    digest = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def load():
    index = WORKER.with_name("printings.tsv")
    header, *rows = index.read_text(encoding="utf8").splitlines()
    protocol, worker_sha, index_sha = header.split("\t")
    assert protocol == "SA27" and sha(WORKER) == worker_sha.lower(), "worker/index mismatch"
    assert hashlib.sha256(("\n".join(rows)+"\n").encode()).hexdigest() == index_sha.lower()
    for row in rows:
        k, n = row.split("\t")
        KEYS.setdefault(n, k)
    return {"worker": worker_sha.lower(), "index": sha(index), "manifest": sha(CATALOG)}


def cards(quantities):
    return deck({KEYS[n]: count for n, count in quantities.items()})


def entries(keys):
    # Preserve order and physical copies. Hidden agenda choices are positional.
    return [deck({k: 1})["cards"][0] for k in keys]


def config(decks, fmt="none", first=1, seed=819):
    return dict(session="command", decks=decks, startingLife=40 if fmt=="commander" else 20,
                formatId=fmt, firstPlayerSeat=first, seed=seed, aiSeat=0, aiSeats=[])


def printed(c, physical):
    row = INDEX[physical]
    assert c["printingKey"] == physical and c["name"] == row["name"], (physical, c)
    assert c["currentType"] and c["currentRules"], (physical, c)
    assert HAN.search(c["currentRules"]), (physical, "missing Chinese rules", c["currentRules"][:150])
    return c


def quiet(t):
    return t.request.get("kind") == "InputPassPriority" and not t.view["stackCount"]


def main(t, seat=1):
    return t.seat == seat and t.view["turnSeat"] == seat and t.view["phase"] == "MAIN1" and quiet(t)


def same(t, zone, seat, physical):
    def find(view):
        obj, = [c for c in view["players"][seat-1][zone] if c.get("printingKey") == physical]
        return printed(obj, physical)
    first = find(t.views[0])
    for v in t.views[1:]:
        assert find(v) == first, (physical, seat)
    return first


def public_stack(t, physical, kind=None):
    matches = []
    for v in t.views:
        items = [s for s in v["stackItems"] if s.get("source", {}).get("printingKey") == physical]
        matches.append([(s["id"], s["kind"], s["source"]["name"], s.get("controllerSeat")) for s in items])
    assert all(m == matches[0] for m in matches)
    if matches[0]:
        assert all(m[2] == INDEX[physical]["name"] for m in matches[0])
    return any(kind is None or m[1] == kind for m in matches[0])


class Session(Match):
    def __init__(self, proc, seats, proof):
        self.proof = proof
        self.steps = deque(maxlen=16)
        self.history = hashlib.sha256()
        super().__init__(proc, seats)

    def read(self):
        if self.proof.get("key") == "PVAN/107":
            # Squee reveals each opponent's hand, never the owner's hand.
            self.frame = json.loads(self.proc.stdout.readline())
            self.views = self.frame["views"]
            assert len(self.views) == self.seats and self.seats in (2, 4)
            for i, view in enumerate(self.views):
                assert [p["seat"] for p in view["players"]] == list(range(1, self.seats + 1))
                assert any(c.get("printingKey") == "PVAN/107" for c in view["players"][0]["commandCards"])
                for j, public in enumerate(view["players"]):
                    if i == j:
                        continue
                    assert not public["sideboardCards"]
                    if j == 0:
                        assert not public["hand"]
                        continue
                    owner = self.views[j]["players"][j]
                    assert len(public["hand"]) == public["handCount"] == len(owner["hand"])
                    for c, ref in zip(public["hand"], owner["hand"]):
                        assert (c["id"],c["printingKey"],c["name"]) == (ref["id"],ref["printingKey"],ref["name"])
            self.view = self.views[0]
            self.request = self.frame["request"]
            self.seat = self.request["seat"]
            self.options = {o["id"]: o["label"] for o in self.request.get("options", [])}
        else:
            super().read()
        assert self.frame["type"] == "request", self.frame.get("type")
        for v in self.views:
            if v.get("playableCommand"):
                assert v["seat"] == self.seat
                assert self.request["kind"] == "InputPassPriority"
                assert all(key(c) in self.options for c in v["playableCommand"])
        self.steps.append((self.seat, self.view["turn"], self.view["phase"], self.request["kind"],
                           self.request.get("message","")[:70], list(self.options)[:10]))
        self.proof["frames"] = self.proof.get("frames", 0) + 1
        if self.proof["frames"] > 4000:
            raise AssertionError("unexpected number of requests")
        for s in self.view["stackItems"]:
            source = s.get("source", {})
            if source.get("printingKey") in INDEX:
                for view in self.views:
                    item, = [item for item in view["stackItems"] if item["id"] == s["id"]]
                    printed(item["source"], source["printingKey"])
                    assert HAN.search(item["description"]), (source["printingKey"], item["description"])
                self.proof.setdefault("sources", {})[source["printingKey"]] = s["kind"]

    def send(self, action):
        self.history.update(json.dumps(action, sort_keys=True).encode())
        if action.get("option") not in ("ok", "keep"):
            self.proof.setdefault("choices", []).append((self.seat, self.view["turn"], action.get("option")))
        super().send(action)

    def reject(self, option, seat=None, request=None):
        message = dict(type="respond",session="command",seat=seat or self.seat,option=option,
                       requestId=request if request is not None else self.request["requestId"])
        before = self.frame
        self.proc.stdin.write(json.dumps(message)+"\n")
        self.proc.stdin.flush()
        assert json.loads(self.proc.stdout.readline())["type"] == "rejected"
        self.read()
        assert before == self.frame
        self.proof.setdefault("rejected", []).append([message["seat"], option])

    def step(self, preferred=()):
        if "submit-order" in self.options:
            order = [int(k.split(":")[1]) for k in self.options if k.startswith("order:")]
            assert order and len(order) == len(set(order))
            return self.send(dict(type="respond",seat=self.seat,requestId=self.request["requestId"],
                                  option="submit-order",order=order))
        selected = {o["id"] for o in self.request["options"] if o.get("selected")}
        for k in (*preferred, "keep", "ok", "confirm-cards", "yes", "choice:0", "player:2"):
            if k in self.options and k not in selected:
                return self.choose(k)
        for k in self.options:
            if k not in selected and k not in ("cancel","back","undo-mana","again"):
                return self.choose(k)
        raise AssertionError(self.steps[-1])

    def reach(self, predicate, limit=300, preferred=()):
        for _ in range(limit):
            if predicate():
                return
            self.step(preferred)
        raise AssertionError(("request limit", self.steps[-1]))


@contextmanager
def launch(cfg, proof, invalid=None):
    proof.update(seed=cfg["seed"], seats=len(cfg["decks"]), format=cfg["formatId"],
                 start=hashlib.sha256(json.dumps(cfg,sort_keys=True).encode()).hexdigest())
    with tempfile.TemporaryDirectory() as d, tempfile.TemporaryFile() as log:
        path = Path(d) / "start.json"
        path.write_text(json.dumps(cfg), encoding="utf8")
        with subprocess.Popen([str(WORKER), str(path)], cwd=d, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                              stderr=log, encoding="utf8") as proc:
            timeout = threading.Timer(int(os.getenv("SA_MODE_TIMEOUT", "110")), proc.kill)
            timeout.start()
            t = None
            try:
                if invalid:
                    data, _ = proc.communicate("")
                    log.seek(0)
                    err = log.read().decode("utf8", "replace")
                    first = next((line.strip() for line in err.splitlines() if line.strip()), "")
                    proof["rejection"] = first[:300]
                    assert proc.returncode == 1 and not data and invalid in first, (
                        proc.returncode, "expected", invalid, "got", first[:200], data[:30])
                    yield None
                else:
                    t = Session(proc, len(cfg["decks"]), proof)
                    yield t
                    proc.stdin.write('{"type":"shutdown","session":"command"}\n')
                    proc.stdin.flush()
                    assert proc.wait(timeout=10) == 0
            except BaseException:
                if t is not None:
                    proof["context"] = list(t.steps)
                if proc.poll() is None:
                    proc.terminate()
                    proc.wait(timeout=10)
                log.seek(0)
                proof["stderr"] = log.read().decode("utf8","replace")[-500:]
                raise
            finally:
                timeout.cancel()
                if t is not None:
                    proof["inputs"] = t.history.hexdigest()

