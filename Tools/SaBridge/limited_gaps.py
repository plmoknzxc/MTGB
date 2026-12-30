"""Rank missing printings in the editor's deterministic Limited sample.

This joins the sample to the matching migration inventory. It grants no approvals.
"""
import argparse
import collections
import csv
import json
from pathlib import Path


def generate(folder):
    seats = collections.defaultdict(set)
    main = collections.defaultdict(set)
    with (folder / "limited-gaps.tsv").open(encoding="utf-8-sig") as f:
        for entry in csv.DictReader(f, delimiter="\t"):
            key = entry["printing"]
            seat = (entry["mode"], int(entry["seats"]), int(entry["seat"]))
            seats[key].add(seat)
            if entry["zone"] == "main":
                main[key].add(seat)
    missing = {}
    with (folder / "cards.jsonl").open(encoding="utf-8") as f:
        for line in f:
            card = json.loads(line)
            for key in card["prints"].keys() & seats.keys():
                if key in missing or card["prints"][key] == "active":
                    raise ValueError(f"Ambiguous or stale sample: {key}")
                missing[key] = card
    if seats.keys() - missing.keys():
        raise ValueError(f"Unknown printings: {sorted(seats.keys() - missing.keys())}")
    with (folder / "limited-priority.csv").open("w", newline="", encoding="utf-8-sig") as f:
        out = csv.writer(f)
        out.writerow(["印刷标识", "中文牌名", "英文牌名", "用于主牌的席位数", "牌池包含的席位数",
                      "抽样玩法", "牌名状态", "印刷状态", "特征"])
        for key in sorted(seats, key=lambda k: (-len(main[k]), -len(seats[k]), k)):
            c = missing[key]
            modes = sorted({seat[0] for seat in seats[key]})
            out.writerow([key, c["zh"], c["name"], len(main[key]), len(seats[key]),
                          "、".join(modes), c["status"], c["prints"][key], " · ".join(c["features"])])
    print(len(missing), "printings,", len({c["name"] for c in missing.values()}), "names")
    print(collections.Counter(c["status"] for c in missing.values()))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="batch directory containing cards.jsonl and limited-gaps.tsv")
    generate(parser.parse_args().folder)
