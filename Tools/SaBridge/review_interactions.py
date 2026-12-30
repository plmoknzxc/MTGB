"""Extra isolated replays. Exercise battlefield actions and responses, never grant admission."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import subprocess
import sys

from review_groups import read_rows, write_rows
from review_matrix import digest
from review_probe import reason


def play(deck, key, seed):
    from replay_limited import Driver, read_decks
    from smoke import duel

    class Active(Driver):
        def select(self, req, view):
            enabled = {o["id"] for o in req["options"] if not o.get("disabled")}
            if req["kind"] == "InputPassPriority":
                own = view["players"][0]
                turn = view["turn"]
                # Leave mana available and try the actual response window, even with a nonempty stack.
                for area in ("hand", "battlefield", "graveyardCards"):
                    for card in own.get(area, []):
                        token = "card:" + str(card["id"])
                        if card.get("printingKey") != key or token not in enabled or (turn, token) in self.played:
                            continue
                        self.played.add((turn, token))
                        counts[area] += 1
                        return token
            if req["kind"] == "InputConfirm" and "yes" in enabled:
                return "yes"
            return super().select(req, view)

    pair = read_decks(deck)
    for position, order in enumerate((pair, pair[::-1])):
        counts = Counter()
        driver = Active([key], True, True)

        def inspect(frame):
            view = frame["views"][0]
            for item in view["stackItems"]:
                if (item.get("source") or {}).get("printingKey") == key:
                    counts["stack_" + item["kind"]] += 1
            if any(c.get("printingKey") == key for p in view["players"] for c in p["battlefield"]):
                counts["field_frames"] += 1

        duel(seed, 1, decks=order, format_id="draft", choose=driver.choose,
             inspect=inspect, allow_lethal_draw=True)
        print(json.dumps(dict(position=position, seed=seed, printing=key,
                              counts=counts, trace=driver.trace.hexdigest())), flush=True)


def check_result(raw, key, seed):
    games = [json.loads(line) for line in raw.splitlines()]
    if [g["position"] for g in games] != [0, 1]:
        raise ValueError("Missing seat order")
    if any(g["seed"] != seed or g["printing"] != key or len(bytes.fromhex(g["trace"])) != 32
           for g in games):
        raise ValueError("Mismatched interaction trace")
    return sum((Counter(g["counts"]) for g in games), Counter())


def run(base, batch, jobs, seed):
    ext = base / f"wave{batch}" / "extended"
    worker = ext / "isolated.exe"
    before = digest(worker)
    rows = read_rows(ext / "probe/隔离对局排查.csv")
    eligible = {r["英文名"]: r for r in rows if r["隔离对局"] == "已出场"}
    out = base / f"batch{batch}"
    staged = set(json.loads((out / "planned-checks.json").read_bytes())["candidates"])
    fixtures = {}
    for folder in ("stress", "staged-interactions"):
        path = ext / folder
        for row in read_rows(path / "隔离对局排查.csv"):
            name = row["英文名"]
            if (name in fixtures or (name in staged) != (folder == "staged-interactions") or
                    any(row[k] != eligible[name][k] for k in ("编号", "脚本指纹", "受检印刷"))):
                raise ValueError("Mismatched interaction deck: " + name)
            fixtures[name] = path / f"deck{int(row['编号'])-1}.tsv"
    if fixtures.keys() != eligible.keys():
        raise ValueError("Incomplete interaction cohort")

    def probe(name):
        row = eligible[name]
        path, key = fixtures[name], row["受检印刷"]
        if not any(line.split()[:3] == ["1", "main", key] for line in path.read_text(encoding="utf8").splitlines()):
            raise ValueError("Missing candidate printing")
        command = [sys.executable, "-B", "-X", "utf8", __file__, "--play", str(path), key, "--seed", str(seed)]

        def once():
            try:
                p = subprocess.run(command, env=dict(os.environ, MTGB_SA_WORKER=str(worker.resolve())),
                                   capture_output=True, encoding="utf8", errors="replace", timeout=40)
            except subprocess.TimeoutExpired:
                return "单牌对局超时", ""
            return (reason(p.stderr) if p.returncode else ""), p.stdout

        error, raw = once()
        counts = Counter()
        if error:
            repeat, _ = once()
            state = "同类中断" if error == repeat else "需单独比对"
        else:
            counts = check_result(raw, key, seed)
            state = "已出场" if counts["field_frames"] or any(k.startswith("stack_") for k in counts) else "未出场"
        return dict(编号=row["编号"], 英文名=name, 脚本指纹=row["脚本指纹"], 印刷=key, 种子=seed,
                    状态=state, 诊断=error, 战场点击=counts["battlefield"], 坟墓场点击=counts["graveyardCards"],
                    堆叠所见=" ".join(sorted(k[6:] for k in counts if k.startswith("stack_"))),
                    牌组摘要=digest(path), 程序摘要=before, 双席轨迹=raw.strip() if not error else "")

    with ThreadPoolExecutor(jobs) as pool:
        results = list(pool.map(probe, eligible))
    if before != digest(worker):
        raise ValueError("Isolated worker changed")
    write_rows(out / f"第{batch}批主动操作.csv", results)
    for category in (True, False):
        print("staged" if category else "pending",
              Counter(row["状态"] for row in results if (row["英文名"] in staged) == category))


def prepare_decks(base, batch, jobs=0):
    """Rebuild the exact participating cohort without granting admission."""
    from review_probe import diagnose
    ext = base / f"wave{batch}" / "extended"
    out = base / f"batch{batch}"
    staged = set(json.loads((out / "planned-checks.json").read_bytes())["candidates"])
    rows = read_rows(ext / "probe/隔离对局排查.csv")
    chosen = [r for r in rows if r["英文名"] in staged]
    if len(chosen) != len(staged) or any(r["隔离对局"] != "已出场" for r in chosen):
        raise ValueError("Staged case missing from standard probe")
    target = ext / "staged-interactions.csv"
    write_rows(target, chosen)
    diagnose(ext / "staged-interactions", target, ext / "isolated.exe",
             ext / "diagnostic.tsv", jobs or 1, bool(jobs), stress=True)
    checks = read_rows(ext / "staged-interactions/隔离对局排查.csv")
    if (len(checks) != len(staged) or {r["英文名"] for r in checks} != staged
            or any(r["隔离对局"] != "已出场" for r in checks)):
        raise ValueError("Review staged stress results")
    return {r["英文名"]: r for r in checks}


def summarize(base, batch, seed):
    """Join by pinned identity. Preserve the first interruption when two fixtures disagree."""
    ext = base / f"wave{batch}" / "extended"
    out = base / f"batch{batch}"
    worker_stamp = digest(ext / "isolated.exe")
    prefix = f"第{batch}批"
    supplemental = prepare_decks(base, batch)
    active = read_rows(out / (prefix + "主动操作.csv"))
    staged = read_rows(out / (prefix + "逐牌核验.csv"))
    pending = read_rows(out / (prefix + "综合复查.csv"))
    probe = read_rows(ext / "probe/隔离对局排查.csv")
    cohort = {r["英文名"]: r for r in probe}
    receipt = json.loads((out / "promoted.json").read_bytes())
    if (len(cohort) != len(probe) or receipt["names"] != len(staged)
            or any(r["引擎"] != "SA" for r in staged)
            or any(r["引擎"] != "Forge" for r in pending)
            or {r["英文名"] for r in staged} != set(supplemental)
            or len(staged) + len(pending) != len(probe)
            or {r["英文名"] for r in staged+pending} != set(cohort)):
        raise ValueError("Inconsistent verified delta")
    by_name = {r["英文名"]: r for r in active}
    if len(by_name) != len(active) or set(by_name) != {k for k, v in cohort.items() if v["隔离对局"] == "已出场"}:
        raise ValueError("Incomplete active probes")
    result = []
    for row in staged + pending:
        name = row["英文名"]
        admitted = row["引擎"] == "SA"
        earlier = cohort[name]
        if any(row[k] != earlier[k] for k in ("脚本指纹", "编号")):
            raise ValueError("Changed cohort row: " + name)
        observed = by_name.get(name)
        if observed:
            folder = "staged-interactions" if admitted else "stress"
            path = ext / folder / f"deck{int(row['编号'])-1}.tsv"
            if (observed["印刷"] != earlier["受检印刷"] or observed["程序摘要"] != worker_stamp
                    or observed["脚本指纹"] != row["脚本指纹"] or observed["编号"] != row["编号"]
                    or observed["牌组摘要"] != digest(path) or int(observed["种子"]) != seed):
                raise ValueError("Stale probe: " + name)
            if not observed["诊断"]:
                counts = check_result(observed["双席轨迹"], observed["印刷"], seed)
                status = "已出场" if counts["field_frames"] or any(k.startswith("stack_") for k in counts) else "未出场"
                if observed["状态"] != status:
                    raise ValueError("Inconsistent trace: " + name)
            elif observed["状态"] not in ("同类中断", "需单独比对"):
                raise ValueError("Unclassified failure: " + name)
        issue = earlier["诊断"] if earlier["隔离对局"] == "中断" else (
            row["补测诊断"] if row.get("补测出场") == "中断" else (observed or {}).get("诊断", ""))
        if admitted and (issue or not observed or observed["状态"] != "已出场"):
            raise ValueError("Review staged interaction: " + name)
        result.append(dict(编号=row["编号"], 中文名=row["中文名"], 英文名=name, 引擎=row["引擎"],
                           结论="已接入" if admitted else "隔离中断" if issue else "缺专项证据",
                           隔离诊断=issue, 核验路径=row.get("核验路径", ""),
                           待处理="" if admitted else row["下一步"], 首轮=earlier["隔离对局"],
                           换组补测=supplemental[name]["隔离对局"] if admitted else row["补测出场"],
                           主动操作=(observed or {}).get("状态", "中断已复现"),
                           主动操作诊断=(observed or {}).get("诊断", ""),
                           受检印刷=earlier["受检印刷"], 脚本指纹=row["脚本指纹"]))
    write_rows(out / (prefix + "全量分流.csv"), sorted(result, key=lambda r: int(r["编号"])))
    for label in ("隔离中断", "缺专项证据"):
        group = sorted((r for r in result if r["结论"] == label),
                       key=lambda r: (r["隔离诊断"], r["待处理"], int(r["编号"])))
        if group:
            write_rows(out / (prefix + label + ".csv"), group)
    print(Counter(r["结论"] for r in result))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("batch", type=int, nargs="?")
    parser.add_argument("--play", nargs=2)
    parser.add_argument("--summary", action="store_true")
    parser.add_argument("--seed", type=int, default=921)
    parser.add_argument("--jobs", type=int, choices=range(1, 7), default=3)
    args = parser.parse_args()
    if args.play:
        play(Path(args.play[0]), args.play[1], args.seed)
    elif args.batch and args.summary:
        summarize(Path(".tools/sa-plan"), args.batch, args.seed)
    elif args.batch:
        prepare_decks(Path(".tools/sa-plan"), args.batch, args.jobs)
        run(Path(".tools/sa-plan"), args.batch, args.jobs, args.seed)
    else:
        parser.error("Specify the batch")
