"""Plan follow-up work from actual seat-one Limited matchups, never grant approval."""
import argparse
from collections import Counter, defaultdict
import csv
import json
from pathlib import Path

import limited_gaps


def matchups(rows):
    pools = defaultdict(lambda: defaultdict(set))
    for row in rows:
        count, seat = int(row["seats"]), int(row["seat"])
        if not 1 <= seat <= count or row["zone"] not in {"main", "side"}:
            raise ValueError(row)
        # This format requires its own mode support even with a complete deck.
        if row["mode"] != "omniscience-draft":
            pools[row["mode"], count][seat].add(row["printing"])
    pending = []
    for (mode, count), seats in pools.items():
        for seat in range(2, count + 1):
            keys = seats[1] | seats[seat]
            if keys:
                pending.append((len(keys), mode, count, seat, keys))
    return sorted(pending)


def generate(folder, source):
    limited_gaps.generate(folder)
    with (folder / "limited-gaps.tsv").open(encoding="utf-8-sig", newline="") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    with (folder / "limited-priority.csv").open(encoding="utf-8-sig", newline="") as f:
        priority = list(csv.DictReader(f))
    with source.open(encoding="utf-8-sig", newline="") as f:
        reader = csv.reader(f)
        next(reader)
        original = {}
        for row in reader:
            if row[4] in original or not row[5]:
                raise ValueError(row[4])
            original[row[4]] = (row[0], row[5])
    related = Counter()
    with (folder / "cards.jsonl").open(encoding="utf8") as f:
        for card in map(json.loads, f):
            name = card["name"]
            if name in original and original[name][1] != card["script_sha256"]:
                raise ValueError("Changed candidate: " + name)
            if card["status"] == "candidate":
                related[" · ".join(card["features"])] += 1

    pairs = matchups(rows)
    closest = set()
    with (folder / "closest-pair.csv").open("w", encoding="utf-8-sig", newline="") as f:
        out = csv.writer(f)
        out.writerow(["玩法", "席位", "印刷标识", "中文牌名", "英文牌名", "所在区域", "涉及席位数", "特征"])
        if pairs:
            _, mode, count, other, closest = pairs[0]
            zones = defaultdict(list)
            for row in rows:
                if (row["mode"] == mode and int(row["seats"]) == count and int(row["seat"]) in (1, other)):
                    zones[row["printing"]].append(row["seat"] + (" 主牌" if row["zone"] == "main" else " 备牌"))
            for p in priority:
                key = p["印刷标识"]
                if key in closest:
                    out.writerow([mode, f"1 vs {other}", key, p["中文牌名"], p["英文牌名"],
                                  "、".join(zones[key]), p["牌池包含的席位数"], p["特征"]])

    with (folder / "limited-next.csv").open("w", encoding="utf-8-sig", newline="") as f:
        out = csv.writer(f)
        out.writerow(["最近一对所缺", "原候选范围", "印刷标识", "中文牌名", "英文牌名", "主牌席位数",
                      "牌池席位数", "玩法", "特征", "同特征待查牌名数（含自身，未验证）"])
        for p in sorted(priority, key=lambda p: p["印刷标识"] not in closest):
            key, name = p["印刷标识"], p["英文牌名"]
            group = "第" + original[name][0] + "组" if name in original else "清单外"
            out.writerow(["是" if key in closest else "", group, key, p["中文牌名"], name,
                          p["用于主牌的席位数"], p["牌池包含的席位数"], p["抽样玩法"], p["特征"],
                          related[p["特征"]]])
    if pairs:
        print("Closest pending matchup:", pairs[0][:4])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("source", type=Path, help="Original mechanism-candidates.csv")
    args = parser.parse_args()
    generate(args.folder, args.source)
