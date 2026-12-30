"""Reconcile a fixed candidate list with a locally promoted migration batch.

Candidate membership is by script identity. Never treat a matched name or a
successful load as verification, and keep additions outside the original list.
"""
import argparse
from collections import Counter
import csv
import json
from pathlib import Path


def read_json(folder, name):
    return json.loads((folder / name).read_bytes())


def generate(source, folder):
    trial = read_json(folder, "trial.json")
    receipt = read_json(folder, "promoted.json")
    delta = read_json(folder, "new-printings.json")
    copies = Counter(delta.values())
    if (len(copies), len(delta)) != (receipt["names"], receipt["printings"]):
        raise ValueError("Batch size differs from promotion receipt")
    for platform in ("win", "linux"):
        if read_json(folder, f"per-print-{platform}.json")["passed"] != delta:
            raise ValueError(f"Missing per-print evidence for {platform}")

    with (folder / "cards.jsonl").open(encoding="utf8") as f:
        cards = {card["name"]: card for card in map(json.loads, f)}
    for key, name in delta.items():
        card = cards[name]
        if (card["prints"].get(key) != "active" or card["status"] != "active"
                or not card["cases"] or trial["cards"].get(name) != card["script_sha256"]):
            raise ValueError(f"Missing active script or case for {key}")

    with source.open(encoding="utf-8-sig", newline="") as f:
        reader = csv.reader(f)
        header = next(reader)
        rows = list(reader)
    original = set()
    for row in rows:
        name, digest = row[4:6]
        if name in original or not digest or cards[name]["script_sha256"] != digest:
            raise ValueError(f"Duplicate or changed candidate: {name}")
        original.add(name)
    for name in sorted(copies.keys() - original):
        card = cards[name]
        rows.append(["清单外", "", "", card["zh"], name, card["script_sha256"], " · ".join(card["features"])])

    counts = Counter()
    results = []
    for row in rows:
        name = row[4]
        card = cards[name]
        state = "本批接入" if name in copies else "此前已接入" if card["status"] == "active" else "未接入"
        counts[row[0], state] += 1
        spec = trial["checks"].get(name, {})
        effects = [spec.get("event", ""), spec.get("target", ""), "循环" if spec.get("cycling") else ""]
        results.append([state, copies[name], " · ".join(filter(None, effects)), *row])
    with (folder / "mechanism-results.csv").open("w", encoding="utf-8-sig", newline="") as f:
        out = csv.writer(f)
        out.writerow(["接入状态", "本批新增印刷数", "验证分支", *header])
        out.writerows(sorted(results, key=lambda row: not row[1]))
    return counts


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="original mechanism-candidates.csv")
    parser.add_argument("folder", type=Path, help="promoted batch directory")
    args = parser.parse_args()
    print(generate(args.source, args.folder))
