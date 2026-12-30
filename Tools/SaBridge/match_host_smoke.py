"""Linux only. Compare identical SA worker requests and check process isolation."""
import argparse
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time
import uuid

from smoke import DECK


def children(pid):
    return [int(v) for v in Path(f"/proc/{pid}/task/{pid}/children").read_text().split()]


def pss(pid):
    for row in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines():
        if row.startswith("Pss:"):
            return int(row.split()[1])
    raise RuntimeError("missing PSS")


def wait_for(host, count):
    until = time.monotonic() + 5
    while len(children(host.pid)) != count:
        assert time.monotonic() < until, "SA child was not reaped"
        time.sleep(.05)


def exercise(folder, worker, count, shared):
    env = dict(os.environ, MTGB_SA_HOST="mtgb." + uuid.uuid4().hex)
    exe = str(worker) + ("-relay" if shared else "")
    host = subprocess.Popen([worker, "--match-host"], env=env, cwd=folder) if shared else None
    matches, times, openings = {}, [], []

    def send(i, command):
        proc = matches[i]
        proc.stdin.write(json.dumps(dict(command, session=str(i))) + "\n")
        proc.stdin.flush()

    def read(i):
        result = json.loads(matches[i].stdout.readline())
        assert result["session"] == str(i)
        for seat, view in enumerate(result["views"]):
            assert not view["players"][1 - seat]["hand"]
        return result

    try:
        for i in range(count):
            path = folder / f"{i}.json"
            path.write_text(json.dumps(dict(session=str(i), seed=42+i, startingLife=20, aiSeat=0,
                                            formatId="none", firstPlayerSeat=1, decks=[DECK, DECK])))
            now = time.monotonic()
            matches[i] = subprocess.Popen([exe, path], env=env, cwd=folder, stdin=subprocess.PIPE,
                                          stdout=subprocess.PIPE, text=True, encoding="utf8")
            openings.append(read(i))
            times.append(1000 * (time.monotonic() - now))
            if i+1 in (1, 4, 8, count):
                processes = [p.pid for p in matches.values()]
                if host:
                    assert len(children(host.pid)) == i+1
                    processes.extend([host.pid] + children(host.pid))
                print("shared" if shared else "cold", i+1, "PSS MiB",
                      round(sum(map(pss, processes)) / 1024, 1))
        print("median opening ms excluding first", round(statistics.median(times[1:]), 1))
        if host:
            # Crash one worker and stop another relay. Surviving tables must still
            # accept their own actions. Only the children of this test host are touched.
            os.kill(children(host.pid)[0], 9)
            until = time.monotonic() + 4
            while all(p.poll() is None for p in matches.values()):
                assert time.monotonic() < until
                time.sleep(.05)
            failed = [i for i, p in matches.items() if p.poll() is not None]
            assert len(failed) == 1 and matches.pop(failed[0]).returncode != 0
            _, relay = matches.popitem()
            relay.kill()
            relay.wait(timeout=3)
            wait_for(host, count-2)
        for i in matches:
            send(i, dict(type="concede", seat=1))
            assert read(i)["winnerSeat"] == 2
            send(i, dict(type="shutdown"))
            assert matches[i].wait(timeout=3) == 0
        if host:
            wait_for(host, 0)
        return openings
    finally:
        for p in matches.values():
            if p.poll() is None:
                p.kill()
                p.wait()
        if host:
            host.terminate()
            host.wait()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("worker", type=Path)
    parser.add_argument("--tables", type=int, default=8, choices=range(3, 33))
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as d:
        standalone = exercise(Path(d), args.worker.resolve(), args.tables, False)
        shared = exercise(Path(d), args.worker.resolve(), args.tables, True)
        assert standalone == shared, "different opening projections"
        print("PASS shared match host")
