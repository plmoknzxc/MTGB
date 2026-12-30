"""Replay failed MTG audit starts against a compatible SA worker, without modifying the audit.

Requires the local TCG-AI checkout. Original choices are never silently replaced:
a changed prompt is recorded and replay stops when an action is unavailable.
Use --training to restore the recorded batch's policies and sampling streams.
Otherwise continuation uses the deterministic fallback. --reviews also plays
each original failed review from start, once per root choice, without snapshots.
"""
import argparse
from collections import Counter, deque
from concurrent.futures import ThreadPoolExecutor
import gzip
import json
from pathlib import Path
import sys


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("audit", type=Path)
    ap.add_argument("output", type=Path)
    ap.add_argument("--worker", type=Path, required=True)
    ap.add_argument("--tcg-ai", type=Path, required=True, help="trusted local Python checkout")
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--steps", type=int, default=5000)
    ap.add_argument("--seed", type=int, action="append")
    ap.add_argument("--training", action="store_true")
    ap.add_argument("--reviews", action="store_true")
    ap.add_argument("--resume-on-change", action="store_true",
                    help="when a previously offered choice is blocked, continue with the policy")
    args = ap.parse_args()
    sys.path.insert(0, str(args.tcg_ai.resolve(strict=True)))
    from tcg_ai.games.mtg.sa import Duel, catalog
    from tcg_ai.games.mtg.runner import fingerprint
    from tcg_ai.games.mtg.policy import Player, Policy
    from tcg_ai.games.mtg.snapshot import remember

    def policies(record, sample):
        import numpy as np
        t = int(record["update"]) - 1
        model = Policy.load(args.audit / (f"weights/{t:03}.npz" if t else "start.npz"))
        frozen = record["frozen"]
        if frozen and record["rival"] not in ("anchor", "previous"):
            raise ValueError("unknown rival checkpoint")
        rival = Policy.load(args.audit / (record["rival"] + ".npz")) if frozen else None
        seed = record["start"]["seed"]
        return {s: Player(rival if frozen == s else model,
                          np.random.default_rng([seed, s]) if sample and frozen != s else None)
                for s in (1, 2)}

    worker = args.worker.resolve(strict=True)
    header, _ = catalog(worker)
    cases = json.loads((args.audit / "audit.json").read_bytes())["errors"]
    if args.seed:
        cases = [c for c in cases if c["seed"] in args.seed]
        if {c["seed"] for c in cases} != set(args.seed):
            ap.error("unknown failure seed")
    if not cases or len({r["seed"] for r in cases}) != len(cases):
        ap.error("empty audit or duplicate seed")
    if args.reviews:
        # Only original worlds have a reproducible recorded prefix. Permuting
        # unknown cards in other worlds can make that prefix intentionally invalid.
        for file in sorted((args.audit / "reviews").glob("*.json")):
            for review in json.loads(file.read_bytes()):
                if review["worlds"][0]["status"] != "engine_error":
                    continue
                c = review["root"]
                for arm, action in enumerate(c["options"]):
                    cases.append(dict(seed=review["seed"], kind="review", steps=c["step"] - 1,
                                      root=c, arm=arm, action=action))
    args.output.mkdir(parents=True, exist_ok=False)

    def run(case):
        seed = int(case["seed"])
        record = json.loads(gzip.decompress((args.audit / "games" / f"{seed}.json.gz").read_bytes()))
        start = record["start"]
        if (record["engine"][::2] != header[::2] or start["seed"] != seed
                or ("arm" not in case and record["steps"] != case["steps"])
                or len(record["moves"]) < record["steps"]):
            raise ValueError(f"wrong engine, catalog or recording for {seed}")
        review = "arm" in case
        tag = str(seed) if not review else f"{seed}-arm{case['arm']}"
        picked = record["moves"][:case["steps"]] if review else record["moves"]
        row = dict(seed=seed, case=tag, kind=case["kind"], expected=case["steps"], recorded=len(picked),
                   status="failed", exact_prefix=0)
        recent = deque(maxlen=8)
        players = (policies(record, not review) if args.training or review
                   else {i: Player() for i in (1, 2)})
        consumed = 0
        extra = []
        with Duel(worker, timeout=180, max_steps=args.steps) as env:
            try:
                d = env.reset(start)
                while d:
                    i = env.steps
                    fp = fingerprint(d)
                    player = players[d.seat]
                    prediction = player.choose(d)[0] if args.training and not review else None
                    if i < len(picked) and "blocked" not in row:
                        expected, action = picked[i]
                        if fp != expected:
                            row.setdefault("diverged", i)
                        if action not in d.actions:
                            if review or not args.resume_on_change:
                                raise ValueError(f"step {i} unavailable {action} in {d.actions[:12]}")
                            row["blocked"] = dict(step=i, action=action, available=d.actions)
                        else:
                            if prediction is not None and prediction != action:
                                row.setdefault("policy_changed", i)
                            if "diverged" not in row:
                                row["exact_prefix"] += 1
                            if prediction is None:
                                remember(players, d, action)
                            consumed += 1
                    if i >= len(picked) or "blocked" in row:
                        if review and i == len(picked):
                            c = case["root"]
                            if ((d.seat, d.kind, d.source) != (c["seat"], c["kind"], c["source"])
                                    or not set(c["options"]).issubset(d.actions)):
                                raise ValueError("review root mismatch")
                            action = case["action"]
                            remember(players, d, action)
                        else:
                            action = prediction if prediction is not None else player.choose(d)[0]
                        extra.append([fp, action])
                    opt = next(o for o in d.options if o["id"] == action)
                    recent.append([i, env.turn, d.seat, d.kind, d.source, d.message[:95],
                                   action, opt.get("label","")[:90]])
                    if len(extra) == 1:
                        row["crossing"] = list(recent)
                    d = env.step(action)
                if (consumed != len(picked) and "blocked" not in row) or (review and not extra):
                    raise ValueError("ended before consuming recorded actions")
                row.update(status="ended", winners=env.winners)
            except Exception as e:
                row.update(error=str(e)[:900], recent=list(recent))
            row.update(steps=env.steps, turn=env.turn, consumed=consumed)
        if extra:
            with gzip.open(args.output / f"{tag}.moves.json.gz","wt",encoding="utf8") as out:
                json.dump(extra, out)
        (args.output / f"{tag}.json").write_text(json.dumps(row, ensure_ascii=False, indent=1), encoding="utf8")
        print(tag, row["expected"], row["steps"], row["turn"], row.get("diverged","-"),
              row.get("error",row["status"])[:140].strip(), flush=True)
        return row

    with ThreadPoolExecutor(args.jobs) as pool:
        rows = list(pool.map(run, sorted(cases, key=lambda c: c["kind"]=="step_limit")))
    summary = dict(engine=header, total=len(rows), outcomes=Counter(r["status"] for r in rows),
                   exact=sum(r["exact_prefix"] == r["recorded"] for r in rows),
                   changed=[r["case"] for r in rows if "diverged" in r],
                   resumed=[r["case"] for r in rows if "blocked" in r],
                   policy_changed=[r["case"] for r in rows if "policy_changed" in r])
    (args.output / "summary.json").write_text(json.dumps(summary,indent=2),encoding="utf8")
    print(summary)
    return int(any(r["status"] != "ended" for r in rows))


if __name__ == "__main__":
    raise SystemExit(main())

