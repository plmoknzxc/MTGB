"""Find cards that may reuse a verified event, including cross-type and hybrid variants."""
import argparse
from collections import defaultdict
import csv
import json
import re
from pathlib import Path

from auto_family import fingerprint
from catalog import load_sources
from probe_batch import inventory


def effect_key(script):
    """Group similar candidates, never use this lossy key for approval."""
    ignore = ("Name:", "ManaCost:", "Types:", "PT:", "Oracle:", "DeckHints:", "DeckNeeds:", "DeckHas:")
    plain = {"Flying", "Haste", "First Strike", "Double Strike", "Lifelink", "Vigilance", "Trample",
             "Deathtouch", "Menace", "Defender", "Reach", "Flash"}
    lines = []
    for line in script.splitlines():
        if not line or line.startswith(ignore) or (line.startswith("K:") and line[2:] in plain):
            continue
        # Normalize prices, counts and reminder text. Preserve sources, zones,
        # predicates, operation order and the tap/sacrifice part of a cost.
        line = re.sub(r" \| (?:SpellDescription|TriggerDescription|Description)\$ [^|]*", "", line)
        line = re.sub(r"Cost\$ (?:[0-9WUBRGCSPX]+ )+(?=[TQ]|\|)", "Cost$ ", line)
        lines.append(re.sub(r"\d+", "#", line.strip()))
    return tuple(lines)


def scan(root, baseline, batch):
    rev, scripts, _, _, _, _ = load_sources(str(root))
    previous = {c["name"] for c in inventory(baseline, rev) if c["status"] == "active"}
    trial = json.loads((batch / "trial.json").read_bytes())
    if trial["engine"] != rev:
        raise ValueError("Wrong SA revision")
    refs = defaultdict(list)
    priority = set()
    if (baseline / "limited-next.csv").exists():
        with (baseline / "limited-next.csv").open(encoding="utf-8-sig") as f:
            priority = {r["英文牌名"] for r in csv.DictReader(f) if r["最近一对所缺"]}
    for name in sorted(trial["cards"].keys() - previous):
        script, = scripts[name]
        if fingerprint(script) != trial["cards"][name]:
            raise ValueError("Changed reference " + name)
        key = effect_key(script)
        if key:
            refs[key].append(name)
    rows = []
    for card in inventory(batch, rev):
        if card["status"] != "candidate":
            continue
        name = card["name"]
        script, = scripts[name]
        if fingerprint(script) != card["script_sha256"]:
            raise ValueError("Changed candidate " + name)
        similar = refs.get(effect_key(script))
        if similar:
            cost = next((s[9:] for s in script.splitlines() if s.startswith("ManaCost:")), "")
            rows.append(("是" if priority.intersection(similar) else "", name, card["zh"], cost,
                         "、".join(similar), script.partition("Oracle:")[2].strip(), card["script_sha256"]))
    with (batch / "related-review.csv").open("w", newline="", encoding="utf-8-sig") as f:
        writer = csv.writer(f)
        writer.writerow(["关联上轮优先牌", "英文牌名", "中文牌名", "费用", "同类样本", "需复核的完整规则", "脚本摘要"])
        writer.writerows(sorted(rows, key=lambda row: (not row[0], row[1])))
    return len(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("root", "baseline", "batch"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    print(scan(args.root, args.baseline, args.batch), "related candidates, not approved")
